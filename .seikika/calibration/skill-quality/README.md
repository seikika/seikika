# skill-quality calibration cases

Cases with known verdicts for the `skill-quality` rubric (`.seikika/standards/skills.yaml`,
D01M92BWVM0DGQ2WAM3F7CZGK53). Each file describes an invented skill in `facts` and gives the verdict
each listed criterion should get in `expected`. An assessor answers them from
`seikika assess calibrate .seikika --rubric skill-quality --brief` without reading these files, and
commits its answers under `runs/`.

If you are about to assess skills, do not read on: the expected verdicts are in the case files.
