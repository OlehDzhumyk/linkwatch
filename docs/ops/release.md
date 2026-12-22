# Release and rollback

Tasks 0265, 0243. Files: `.github/workflows/release.yml`, `packaging/build-deb.sh`,
`packaging/check-deb.sh`, `packaging/build-rpm.sh`, `packaging/check-rpm.sh`,
`packaging/publish-release.sh`. Only the owner makes a release or a deploy (`docs/process/coordinator.md`).

## Release

1. CHANGELOG: the `Unreleased` section becomes the version section.
2. `Cargo.toml` `version` is the new version. The verify job stops when the tag and this differ.
3. GitHub CI on that commit is green. The publish step checks this and stops without a green run.
4. Push the tag `v<version>`. `release.yml` verifies, builds the musl binaries and the `.deb`,
   `.rpm` and `.tar.gz` files for amd64 and arm64, checks each `.deb` and
   `.rpm` with `packaging/check-deb.sh` or `packaging/check-rpm.sh`, and creates the GitHub release with
   `SHA256SUMS.txt`. The publish step stops when one of the six files is missing, when
   `SHA256SUMS.txt` does not list it, or when another file is in the folder.

A manual start of `release.yml` (`workflow_dispatch`) is a dry run: it verifies and builds, and
publishes nothing. The publish step stops when the release of the tag exists already: a
published release is never replaced. Its table test is `packaging/publish-release.test.sh` (CI).

## Rollback of a bad release

1. Hide the bad release: `gh release edit v<bad> --draft`. The "latest" link goes back to the
   release before it. Do not delete the tag: a deleted and pushed again tag can give two
   different files under one name.
2. On each host, first remove from `/etc/linkwatch/linkwatch.toml` each key that only the bad
   version knows. The config reader has `deny_unknown_fields`, and the downgrade restarts the
   service (`postinst`): with such a key the older version does not start. Recorded sessions
   need nothing: the session reader ignores fields it does not know.
3. Then install the release before it: `sudo dpkg -i --force-confold linkwatch_<good>_<arch>.deb`.
   dpkg prints "downgrading"; the config in `/etc/linkwatch` stays (checked in Docker,
   2026-12-06: install, edit the config, install an older version, the edit is there).
   On an rpm system, first check the file against `SHA256SUMS.txt` (`docs/INSTALL.md` section 2):
   the packages have no signature. Then: `sudo dnf downgrade ./linkwatch_<good>.<arch>.rpm`. dnf
   says that it skipped the signature check. `rpm -U --oldpackage` refuses an unsigned package on
   Fedora 45 (checked in a Fedora 45 container, 2026-12-22: 1.1.2 to 1.1.1, the edited config stays
   and the service restarts).
   Releases up to 1.1.1 have no `.rpm`. When the first release with an `.rpm` is the bad one, there
   is no older one to install: run `sudo systemctl disable --now linkwatch` and wait for the patch
   version. Install it, then run `sudo systemctl enable --now linkwatch`.
4. Fix in a new patch version (`v<bad>` + 1). Never publish a second build under the same tag.

A publish that failed half way (an upload error) leaves a draft release; a re-run then stops with
"exists". Delete the draft (`gh release delete v<version>`, without `--cleanup-tag`), then re-run
the job.

A tag with a suffix (`v1.0.0-rc.1`) is published as a pre-release: it never becomes "Latest".
Its package version is `1.0.0~rc.1`, so dpkg upgrades it to `1.0.0`. The `.deb` file name keeps
the tag form (`linkwatch_1.0.0-rc.1_amd64.deb`): GitHub changes `~` in asset names, and
`publish-release.sh` stops on such a name (task 0511). The `.rpm` has the same two forms.

Not tried yet: step 1 on GitHub. Step 1 needs a release to hide; try it on the first release
candidate that the owner publishes, before the users get the link.
