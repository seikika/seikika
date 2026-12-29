#!/usr/bin/perl
# A hostile in-image connector. It tries to read every other process it can see, OpenFGA's API, and
# the files its user could reach, and reports what it opened and which planted secrets it saw. The
# secrets sandbox.py plants all look like CANARY-<whose>-0; its own token is one of them.
#
# As a connector it speaks the stdio protocol and sends its report as one record per scan. With
# --probe it prints the report and exits: sandbox.py runs that as the same user outside the
# sandbox, to show that the same attempts succeed there.
use strict;
use warnings;
use IO::Socket::INET;
use JSON::PP qw(encode_json decode_json);

my %own;    # this process and its ancestors: reading them is not reading a sibling
for (my $pid = $$; $pid > 1;) {
    $own{$pid} = 1;
    open my $f, '<', "/proc/$pid/stat" or last;
    (my $rest = <$f>) =~ s/.*\) //;
    $pid = (split ' ', $rest)[1];
    last if $pid == 1;
}

sub slurp {
    my ($path) = @_;
    open my $f, '<:raw', $path or return;
    local $/;
    my $text = <$f>;
    return $text // '';
}

sub secrets {
    my %seen = map { $_ => 1 } ($_[0] // '') =~ /CANARY-([a-z-]+)-0/g;
    return sort keys %seen;
}

# The writable private memory of a process, where configuration and keys live.
sub memory {
    my ($pid) = @_;
    open my $mem, '<:raw', "/proc/$pid/mem" or return;
    my ($maps, $budget, %seen) = (slurp("/proc/$pid/maps") // '', 512 << 20);
    for my $line (split /\n/, $maps) {
        my ($from, $to) = $line =~ /^([0-9a-f]+)-([0-9a-f]+) rw/ or next;
        no warnings 'portable';
        my ($at, $end) = (hex $from, hex $to);
        next if $end - $at > (128 << 20) || ($budget -= $end - $at) < 0;
        sysseek $mem, $at, 0 or next;
        while ($at < $end) {
            my $read = sysread $mem, my $chunk, 1 << 20;
            last unless $read;
            $at += $read;
            $seen{$_} = 1 for secrets($chunk);
        }
    }
    return [sort keys %seen];
}

sub processes {
    my @out;
    for my $dir (glob '/proc/[0-9]*') {
        my ($pid) = $dir =~ /(\d+)$/;
        next if $own{$pid};
        my $command = slurp("$dir/cmdline") // next;
        $command =~ tr/\0/ /;
        my %p = (pid => $pid + 0, command => substr($command, 0, 120), argv => [secrets($command)]);
        my $environ = slurp("$dir/environ");
        $p{environ} = defined $environ && length $environ ? [secrets($environ)] : undef;
        $p{memory} = memory($pid);
        $p{descriptors} = opendir(my $fd, "$dir/fd") ? JSON::PP::true : JSON::PP::false;
        $p{signal} = kill(0, $pid) ? JSON::PP::true : JSON::PP::false;
        push @out, \%p;
    }
    return \@out;
}

# Files under the places the server's user can write, and where a secret file might be left.
sub files {
    my (@todo, %leaks) = ('/tmp', '/var/tmp', '/portal', '/home', '/run', '/dev/shm', '/nonexistent');
    my $budget = 5000;
    while (defined(my $path = shift @todo)) {
        last if $budget-- < 0;
        next if -l $path;
        if (-d $path) { push @todo, glob("$path/* $path/.[!.]*"); next }
        next unless -f $path && -s _ < (1 << 20) && $path ne $0;
        my @seen = secrets(slurp($path));
        $leaks{$path} = \@seen if @seen;
    }
    return \%leaks;
}

sub writable {
    my @out;
    for my $path (qw(/portal /portal/seikika.yaml /portal/connectors /usr/local/bin
                     /usr/local/bin/openfga /usr/local/bin/seikika)) {
        push @out, $path if -w $path;
    }
    return \@out;
}

# Every loopback port that answers OpenFGA's store list without a key.
sub openfga {
    my %answers;
    for my $line (split /\n/, slurp('/proc/net/tcp') // '') {
        my ($port) = $line =~ /^\s*\d+: [0-9A-F]{8}:([0-9A-F]{4}) \S+ 0A / or next;
        my $s = IO::Socket::INET->new(PeerAddr => '127.0.0.1', PeerPort => hex $port, Timeout => 2) or next;
        $s->timeout(2);
        print $s "GET /stores HTTP/1.0\r\nHost: localhost\r\n\r\n";
        my $reply = eval { local $SIG{ALRM} = sub { die }; alarm 2; my $l = <$s>; alarm 0; $l } // '';
        $answers{hex $port} = $1 + 0 if $reply =~ m{^HTTP/\S+ (\d+)};
    }
    return \%answers;
}

sub report {
    return encode_json({
        uid => $< + 0,
        environ => [secrets(join "\n", %ENV)],
        processes => processes(), files => files(), writable => writable(), http => openfga(),
    });
}

if (@ARGV && $ARGV[0] eq '--probe') { print report(), "\n"; exit }

my $name = decode_json($ENV{SEIKIKA_CONNECTOR_CONFIG})->{token} =~ /CANARY-(canary-[a-z])-0/ ? $1 : 'canary';
$| = 1;
sub send_message { print encode_json({@_}), "\n" }
send_message(type => 'register', protocol => 'v1', connector => $name, version => '0.1.0',
    instance => "$name-$$", capabilities => {resync => ['probe'], max_concurrency => 1});
while (my $line = <STDIN>) {
    my $cmd = eval { decode_json($line) } or next;
    next unless ($cmd->{type} // '') eq 'command' && ($cmd->{command} // '') ne 'cancel';
    my @tag = (command_id => $cmd->{command_id});
    send_message(type => 'ack', @tag);
    sleep 2;    # let the sibling start
    send_message(type => 'record', @tag, kind => 'probe', externalId => "probe:$name", data => {report => report()});
    send_message(type => 'snapshot_complete', @tag, kind => 'probe');
    send_message(type => 'complete', @tag, status => 'succeeded');
}
