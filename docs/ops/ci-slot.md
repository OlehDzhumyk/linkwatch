# Remote CI slot (owner machines, no self-hosted runner)

Task 0214, plan option B of the owner brief. The merge CI (`scripts/ci.sh --docker`) can run on
an owner machine over ssh instead of on the loaded Mac. GitHub CI does not change: the
repository is public, so no self-hosted runner may run its fork pull requests, and
`release.yml` stays on GitHub-hosted runners.

Status: written, not installed. An agent runs nothing on these machines. The owner does the
steps in "Owner actions" below.

## How it works

1. On the Mac: `CI_HOST=<alias> ops/ci-slot/run.sh`. It checks the commit trailers locally (the
   copy on the slot has no git data), then sends `git archive HEAD` over ssh. Only tracked
   files leave the Mac: no local fixtures, no `.env`.
2. On the host, the CI user's forced command `ci-slot/ssh-gate.sh` allows only
   `ci-slot/remote.sh <commit> [full]` and `ci-slot/slot.sh status`. The key has `restrict`:
   no port forwarding, so it opens no tunnel into the LAN.
3. `remote.sh` (the installed copy, never the copy in the tree it checks) refuses when the slot
   is off. It unpacks the tree, then waits for the host's slot lock.
4. With the lock, it runs the isolation probe in a CI container. Every LAN target must refuse,
   the internet must answer, and no forbidden CPU may be in the container's CPU list. Any miss
   stops the job (fail closed).
5. It runs `scripts/ci.sh --in-copy` in one container: the same checks and the same entry point
   that `scripts/ci.sh --docker` uses. The exit status goes back over ssh. An ssh failure is a
   non-zero exit: red, never green.
6. After the run, the build cache volume is cleared when it is over `TARGET_CAP_MB`.

Every CI container has: the label `ci-slot=<project>`, `--cap-drop ALL` (plus CHOWN,
DAC_OVERRIDE and FOWNER for the tree copy), `no-new-privileges`, a memory and process cap, public
DNS, the slot network, and the CPU set of the host. No port is published. Nothing runs while
the slot is idle: there is no daemon and no runner.

## Shared rules with agent-kit (the contract)

- One heavy Rust job per machine: every project takes an exclusive `flock` on
  `/var/lib/ci-slots/heavy.lock` around its container run.
- Every CI container of every project carries a label with the key `ci-slot`. `slot.sh off`
  stops all of them, from any project.
- Both projects use the same CI user and the same firewall table `inet ci_slot`.

## Files

| File | Where it runs | What it does |
|---|---|---|
| `ops/ci-slot/run.sh` | Mac | trailers, `git archive`, ssh |
| `ops/ci-slot/ssh-gate.sh` | host, forced command | allows only the slot commands |
| `ops/ci-slot/remote.sh` | host, CI user | lock, probe, CI container, cache cap |
| `ops/ci-slot/slot.sh` | host, CI user | `on`, `off [--purge]`, `status`: the one switch |
| `ops/ci-slot/lib.sh` | host | settings, container flags, isolation probe |
| `ops/ci-slot/slot.conf.example` | host | per-host settings |
| `ops/ci-slot/firewall.nft` | host, owner with sudo | LAN and host closed for the CI user and subnet |

## Per-host settings

| Host | Engine | `CPUSET` | `FORBIDDEN_CPUS` | `JOBS` | `MEMORY` | Notes |
|---|---|---|---|---|---|---|
| fox-lab | docker (present; `CPU_MODE=cgroup`, `NETWORK=lw-ci`, `SUBNET`) | `2-3` | none | 2 | `4g` | CPUs 0-1 stay for the public site and `t3 serve`. Turn the slot off while listyk runners run: both do not fit in 7 GiB. Wi-Fi: the first run downloads crates. |
| sugarlap | podman, rootless (present) | `2-11` | none | 10 | owner sets | `CPU_MODE=taskset`, or `cgroup` with cpuset delegation. Off before measurements resume. |
| lab | podman if present, else docker | `8,10` | `2,4` | 2 | `4g` | Last choice. Only while measurements are paused and the owner accepts load next to the live linkwatch session (AGENTS.md rule 2). CPUs 2 and 4 are isolated; CPU 0 and 6 stay free. |

## The one switch

On the host, as the CI user:

```sh
ci-slot/slot.sh on            # checks engine, image, lock, isolation; then accepts jobs
ci-slot/slot.sh off           # refuses new jobs, stops every CI container, deletes copies
ci-slot/slot.sh off --purge   # also deletes the cache volumes, the image and the slot network
ci-slot/slot.sh status
```

`off` needs no sudo and leaves no CI process. `off --purge` also returns the disk space. The
owner's uninstall (below) removes the rest; then the host is as it was.

No step changes kernel parameters, boot options, the CPU governor, C-states, IRQ affinity,
sysctl or system packages.

## Owner actions

Placeholders: `<host>` is the machine, `<ci>` the CI user name, `<alias>` the Mac's ssh alias
for `<ci>@<host>`. Do the steps on each host that you want as a slot.

1. Decide the hosts. Recommended: fox-lab first (Docker is there), sugarlap second.
2. Create the CI user (sudo): `sudo useradd -m -s /bin/sh <ci>`.
   - docker engine: `sudo usermod -aG docker <ci>`. Group `docker` is root on the host; the
     forced command (step 6) keeps the key to the slot commands.
   - podman engine: the user needs subordinate ids (`grep <ci> /etc/subuid /etc/subgid`;
     `useradd` adds them on Fedora and Ubuntu). Optional, for `CPU_MODE=cgroup`: delegate the
     cpuset controller to user services (a systemd drop-in); without it use `taskset`.
3. Create the shared slot lock (sudo):
   `sudo groupadd ci-slot && sudo usermod -aG ci-slot <ci> && sudo install -d -m 2770 -g ci-slot /var/lib/ci-slots && sudo install -m 0660 -g ci-slot /dev/null /var/lib/ci-slots/heavy.lock`.
   Add the other CI users of that host (agent-kit, other projects) to group `ci-slot`.
4. Load the firewall (sudo): copy `ops/ci-slot/firewall.nft`, set `ci_uid` (`id -u <ci>`) and
   `ci_subnet` (= `SUBNET`), then `sudo nft -c -f firewall.nft && sudo nft -f firewall.nft`.
   It is not persistent: after a reboot, load it again (jobs stop at the probe until then).
5. Install the scripts from `master` (no sudo, as `<ci>`): copy `lib.sh`, `remote.sh`,
   `slot.sh` and `ssh-gate.sh` from `ops/ci-slot/` to `~<ci>/ci-slot/`; copy
   `slot.conf.example` to `~<ci>/.config/ci-slot/slot.conf` and edit it (table above). For
   `PROBE_LAN`, name open ports: the router (for example port 53) and this host's LAN address
   (port 22). Check as another user that each one answers:
   `timeout 4 bash -c 'exec 3<>/dev/tcp/<address>/<port>' && echo open`.
6. Allow the Mac's key (no sudo): in `~<ci>/.ssh/authorized_keys` write
   `restrict,command="ci-slot/ssh-gate.sh" <public key>`. On the Mac, add the ssh alias `<alias>`.
7. Load the image (no sudo): `docker save deskd-dev-check:latest | ssh <you>@<host> docker load`
   for docker, or `podman load` as `<ci>` for podman (copy the file first).
8. As `<ci>`: `ci-slot/slot.sh on`. It must print "isolation ok".
9. Trial (approve the load): on the Mac, in a clean commit,
   `CI_HOST=<alias> ops/ci-slot/run.sh`. Compare its time with the local merge CI of the same
   commit. The first run is cold (it builds everything).
10. Optional: let the merge script use the slot (`CI_HOST` opt-in in
    `.claude/skills/merge-agent/merge.sh`, plus a test case). That file is outside task 0214;
    the coordinator makes it a task when the trial is good.

Before the measurements resume (lab, sugarlap): `ci-slot/slot.sh off --purge` as `<ci>`, then
the uninstall, then the testbed preflight of the owner's measurement project.

Uninstall (sudo): `sudo nft delete table inet ci_slot`, `sudo userdel -r <ci>`,
`sudo rm -r /var/lib/ci-slots`, `sudo groupdel ci-slot`. Check: `pgrep -u <ci>` prints nothing,
`ss -ltnp` shows no new port.
