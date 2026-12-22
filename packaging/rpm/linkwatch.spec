# Built by packaging/build-rpm.sh, which defines lw_version, lw_stage and lw_scripts.
# The binary is static and built before: no strip, no debug package, no generated dependencies.
%global debug_package %{nil}
%global __os_install_post %{nil}
%global _build_id_links none
%global _binary_payload w6.xzdio

Name: linkwatch
Version: %{lw_version}
Release: 1
Summary: per-second network path monitor
License: PolyForm-Shield-1.0.0
URL: https://github.com/OlehDzhumyk/linkwatch
Packager: OlehDzhumyk <93152974+OlehDzhumyk@users.noreply.github.com>
AutoReqProv: no
# A path, not a package name: the package of useradd has a different name per distribution.
Requires(post): /usr/sbin/useradd

%description
Finds out whether connection drops come from Wi-Fi, the router, the line
or the internet. Probes each interface every second, records JSON Lines,
serves a web UI and writes incident reports. PolyForm Shield 1.0.0 license.

%install
cp -a "%{lw_stage}/." "%{buildroot}/"

%pre -f %{lw_scripts}/pre

%post -f %{lw_scripts}/post

%preun -f %{lw_scripts}/preun

%postun -f %{lw_scripts}/postun

# noreplace: an upgrade keeps an edited file and puts the new one beside it as .rpmnew.
# Recorded data (/var/lib/linkwatch) and the web token file are not listed, so rpm keeps them.
%files
%attr(0755,root,root) /usr/bin/linkwatch
%attr(0644,root,root) /usr/lib/systemd/system/linkwatch.service
%attr(0644,root,root) /usr/share/applications/linkwatch.desktop
%config(noreplace) %attr(0644,root,root) /etc/sysctl.d/90-linkwatch.conf
%dir %attr(0755,root,root) /etc/linkwatch
%config(noreplace) %attr(0640,root,root) /etc/linkwatch/linkwatch.toml
%dir %attr(0755,root,root) /usr/share/doc/linkwatch
%dir %attr(0755,root,root) /usr/share/doc/linkwatch/examples
%attr(0644,root,root) /usr/share/doc/linkwatch/README.md
%attr(0644,root,root) /usr/share/doc/linkwatch/LICENSE.md
%attr(0644,root,root) /usr/share/doc/linkwatch/FEATURES.md
%attr(0644,root,root) /usr/share/doc/linkwatch/examples/linkwatch.toml
%attr(0644,root,root) /usr/share/doc/linkwatch/examples/site.toml
