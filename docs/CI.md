# Local CI reviews

Run `philon-radar ci --input scan.json --policy /trusted/policy.json > result.sarif`. Policy is optional. Supply `--baseline trusted-scan.json` for new-only review. Use an independently controlled, complete baseline for the same project, scope and scan mode. A changed checkout path changes the project key. Fingerprints bind ecosystem, canonical package, advisory ID and version, independent of installation path.

```json
{"minimumScore":7.0,"newOnly":false,"exceptions":[]}
```

Each exception needs projectKey, workspace, ecosystem, package, version, advisoryId, owner, reason and an RFC 3339 expires timestamp. Require exact matches across every affected occurrence. Expired exceptions do not suppress findings. Scores use 0–10. Unknown scores meet a configured threshold conservatively. No policy means report only. Canceled runs return 130, invalid inputs 1, incomplete coverage 3, blocked findings 2 and success 0. Local inventory without checks is incomplete for CI. SARIF retains unlocated results and omits raw advisory prose and source text.

The [GitHub](../examples/ci/github.yml) and [GitLab](../examples/ci/gitlab.yml) examples assume disposable isolated Linux runners with a read-only owner-provisioned 0.1.0 scanner, private reviewed OSV database and protected policy. Pin RADAR_SHA256 to a verified binary digest in trusted runner configuration. Keep workflow definitions under owner control, disable repository hooks and credentials, do not allow arbitrary PR jobs on persistent runners, and discard the runner after review. No upload or report publication step is included.
