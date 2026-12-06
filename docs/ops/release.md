# Release and rollback

Tasks 0265, 0243. Files: `.github/workflows/release.yml`, `packaging/build-deb.sh`,
`packaging/check-deb.sh`, `packaging/publish-release.sh`. Only the owner makes a release or a deploy (`docs/process/coordinator.md`).

## Release

1. CHANGELOG: the `Unreleased` section becomes the version section.
2. `Cargo.toml` `version` is the new version. The verify job stops when the tag and this differ.
3. GitHub CI on that commit is green. The publish step checks this and stops without a green run.
4. Push the tag `v<version>`. `release.yml` verifies, builds the musl binaries and the `.deb`
   files for amd64 and arm64, checks each `.deb` with `packaging/check-deb.sh`, and creates the
   GitHub release with `SHA256SUMS.txt`.

A manual start of `release.yml` (`workflow_dispatch`) is a dry run: it verifies and builds, and
publishes nothing. The publish step stops when the release of the tag exists already: a
published release is never replaced. Its table test is `packaging/publish-release.test.sh` (CI).

## Rollback of a bad release

1. Hide the bad release: `gh release edit v<bad> --draft`. The "latest" link goes back to the
   release before it. Do not delete the tag: a deleted and pushed again tag can give two
   different files under one name.
2. On each host, install the release before it: `sudo dpkg -i --force-confold linkwatch_<good>_<arch>.deb`.
   dpkg prints "downgrading"; the config in `/etc/linkwatch` stays (checked in Docker,
   2026-12-06: install, edit the config, install an older version, the edit is there).
3. Recorded sessions stay readable by the older version: the session reader ignores fields it
   does not know. The config reader does not (`deny_unknown_fields`): remove a config key that
   only the bad version knows, else the older version does not start.
4. Fix in a new patch version (`v<bad>` + 1). Never publish a second build under the same tag.

Not tried yet: step 1 on GitHub. It needs a release to hide; try it on the first release
candidate that the owner publishes, before the users get the link.
