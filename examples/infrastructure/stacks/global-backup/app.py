from aws_cdk import App, BootstraplessSynthesizer, Stack, aws_s3 as s3

app = App()
stack = Stack(app, "global-backup", synthesizer=BootstraplessSynthesizer())
s3.CfnBucket(
    stack,
    "Backup",
    bucket_name="global-backup",
    tags=[{"key": "Owner", "value": "continuity"}],
    versioning_configuration={"status": "Enabled"},
)
app.synth()
