/tmp/fixture-route.conf:
  file.managed:
    - mode: '0600'
    - contents: |
        owner=operations
        region=east
