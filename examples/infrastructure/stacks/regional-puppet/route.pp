file { '/tmp/fixture-route.conf':
  ensure  => file,
  mode    => '0600',
  content => "owner=networking\nregion=west\n",
}
