The sample passes because a fresh restore succeeded and the readback SHA-256 matches the independently saved original. A listed, readable export from yesterday can have the right filename and still fail the digest comparison. A failed restore blocks release even without digests. Missing or invalid evidence otherwise leaves recovery unknown.

The export service maintainer should repeat the round trip with the actual customer format after storage changes and investigate if matching bytes cannot be opened. The sample leaves usability, permissions and recovery time unverified.
