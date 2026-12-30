%global appid co.hyprlab.Hylki
# The payload is a binary built outside rpmbuild (tools/build-packages.sh),
# with no debug info to extract; its symbol table stays for crash reports
# (#449).
%global debug_package %{nil}

Name:           hylki
Version:        2.3.2
Release:        1%{?dist}
Summary:        A GNOME-native email client
License:        AGPL-3.0-or-later
URL:            https://hylki.hyprlab.co
Source0:        %{name}-%{version}-bin.tar

# Passwords and OAuth tokens are stored via the Secret Service D-Bus API
Recommends:     gnome-keyring
# The GNOME Files right-click entry (Settings -> System -> GNOME Files) is
# a Python extension; this is the loader Files needs for it.
Recommends:     nautilus-python
# S/MIME mail is read, signed and encrypted through gpgsm, a package of its own.
Recommends:     gnupg2-smime
# Optional local document search. Other OCR languages use the system packs.
Suggests:       bubblewrap
Suggests:       tesseract
Suggests:       tesseract-langpack-eng

# Renamed from "veem" in 1.6.0 and from "vireo" in 1.35.0 — upgrades
# replace the old package; user data carries over on first start.
Provides:       vireo = %{version}-%{release}
Obsoletes:      vireo < 1.35.0
Provides:       veem = %{version}-%{release}
Obsoletes:      veem < 1.6.0

%description
Hylki is a desktop email client for Wayland that feels at home in GNOME. It
talks IMAP/SMTP directly, keeps your mail and credentials on your machine,
and blocks trackers by default - no telemetry, no analytics.

%prep
%setup -q -n %{name}-%{version}-bin

%install
install -Dm755 hylki %{buildroot}%{_bindir}/hylki
# The dnf repository on hylki.hyprlab.co, the same file the site serves at
# /rpm/hylki.repo: an RPM installed from a download then updates with the rest
# of the system. noreplace keeps a user's own edits (enabled=0) on upgrade.
install -Dm644 hylki.repo %{buildroot}%{_sysconfdir}/yum.repos.d/hylki.repo
# The beta repository, off: a beta tester turns it on once (dnf config-manager
# setopt hylki-beta.enabled=1) and stays on it, since every package, stable or
# beta, carries the file. Owned by beta builds alone, the first stable to
# overtake a beta would remove it and quietly end the user's betas.
install -Dm644 hylki-beta.repo %{buildroot}%{_sysconfdir}/yum.repos.d/hylki-beta.repo
install -Dm644 %{appid}.desktop %{buildroot}%{_datadir}/applications/%{appid}.desktop
install -Dm644 %{appid}.Calendar.desktop %{buildroot}%{_datadir}/applications/%{appid}.Calendar.desktop
install -Dm644 %{appid}.metainfo.xml %{buildroot}%{_datadir}/metainfo/%{appid}.metainfo.xml
for size in 256x256 512x512; do
    install -Dm644 icons/$size/%{appid}.png \
        %{buildroot}%{_datadir}/icons/hicolor/$size/apps/%{appid}.png
done
install -Dm644 icons/scalable/%{appid}.svg \
    %{buildroot}%{_datadir}/icons/hicolor/scalable/apps/%{appid}.svg
install -Dm644 icons/symbolic/%{appid}-symbolic.svg \
    %{buildroot}%{_datadir}/icons/hicolor/symbolic/apps/%{appid}-symbolic.svg
# Message catalogues, staged by tools/build-packages.sh as
# locale/<lang>/LC_MESSAGES/hylki.mo; the binary looks under
# %{_datadir}/locale beside itself (src/i18n.rs).
for mo in locale/*/LC_MESSAGES/hylki.mo; do
    [ -e "$mo" ] || continue
    install -Dm644 "$mo" %{buildroot}%{_datadir}/"$mo"
done
%find_lang %{name}

%files -f %{name}.lang
%license LICENSE
%{_bindir}/hylki
%config(noreplace) %{_sysconfdir}/yum.repos.d/hylki.repo
%config(noreplace) %{_sysconfdir}/yum.repos.d/hylki-beta.repo
%{_datadir}/applications/%{appid}.desktop
%{_datadir}/applications/%{appid}.Calendar.desktop
%{_datadir}/metainfo/%{appid}.metainfo.xml
%{_datadir}/icons/hicolor/*/apps/%{appid}.png
%{_datadir}/icons/hicolor/scalable/apps/%{appid}.svg
%{_datadir}/icons/hicolor/symbolic/apps/%{appid}-symbolic.svg

%changelog
* Fri Sep 18 2026 Hyprlab <hyprlab@proton.me> - 1.35.0-1
- Vireo is now Hylki: app ID co.hyprlab.Hylki, binary /usr/bin/hylki; user
  config, cache and keyring entries carry over automatically on first start

* Mon Aug 03 2026 Hyprlab <hyprlab@proton.me> - 1.6.0-1
- Veem is now Vireo: app ID co.hyprlab.Vireo, binary /usr/bin/vireo; user
  config, cache and keyring entries migrate automatically on first launch

* Mon Aug 03 2026 Hyprlab <hyprlab@proton.me> - 1.5.1-1
- Native RPM packaging (built from the prebuilt release binary)
