#!/usr/bin/env perl
# A raw v1 connector for examples/connector-scaffold/portal. JSON::PP ships with Perl.
use strict;
use warnings;
use JSON::PP qw(encode_json decode_json);

binmode STDIN, ':raw';
binmode STDOUT, ':raw';
$| = 1;
die "unsupported Seikika connector protocol\n"
    unless ($ENV{SEIKIKA_CONNECTOR_PROTOCOL} // 'v1') eq 'v1';

my $kind = 'example-item';
my $config = decode_json($ENV{SEIKIKA_CONNECTOR_CONFIG} // '{}');
my $seed = $config->{seed} // 'alpha';
my $external = "example:$seed";

sub send_message { print encode_json({ @_ }), "\n" or die "stdout closed\n" }
send_message(type => 'register', connector => 'example', version => '0.1.0', instance => "example-$$",
    capabilities => {resync => [$kind], refresh => {$kind => ['external_ids']}, max_concurrency => 1});

while (my $line = <STDIN>) {
    my $cmd = eval { decode_json($line) };
    next unless ref($cmd) eq 'HASH' && ($cmd->{type} // '') eq 'command';
    my $id = $cmd->{command_id};
    my $verb = $cmd->{command} // '';
    next if !defined($id) || ref($id) || $id eq '' || $verb eq 'cancel';
    my @tag = (command_id => $id);
    send_message(type => 'ack', @tag);
    my $record = sub {
        send_message(type => 'record', @tag, kind => $kind, externalId => $external,
            data => {id => $seed, title => "Example $seed"});
    };
    if ($verb eq 'resync' && ref($cmd->{kinds}) eq 'ARRAY'
            && @{$cmd->{kinds}} == 1 && $cmd->{kinds}[0] eq $kind) {
        $record->();
        send_message(type => 'snapshot_complete', @tag, kind => $kind);
    } elsif ($verb eq 'refresh' && ($cmd->{kind} // '') eq $kind
            && ref($cmd->{external_ids}) eq 'ARRAY' && !exists $cmd->{selector} && !exists $cmd->{since}) {
        for my $key (@{$cmd->{external_ids}}) {
            if ($key eq $external) { $record->() }
            else { send_message(type => 'not_found', @tag, kind => $kind, externalId => $key) }
        }
    } else {
        send_message(type => 'complete', @tag, status => 'failed',
            errors => [{code => 'unsupported', message => 'unsupported command or scope'}]);
        next;
    }
    send_message(type => 'complete', @tag, status => 'succeeded');
}
