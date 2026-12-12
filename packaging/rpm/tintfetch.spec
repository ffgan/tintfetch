# Source tarball comes from `make dist` in the same checkout.
%undefine _debugsource_packages

Name:           tintfetch
Version:        0.3.7
Release:        1%{?dist}
Summary:        System information with colorful distribution artwork
License:        GPL-2.0-or-later AND MIT
URL:            https://github.com/ffgan/tintfetch
Source0:        %{name}-%{version}.tar.gz
BuildRequires:  cargo
BuildRequires:  rust
BuildRequires:  rustfmt
BuildRequires:  python3
BuildRequires:  make
BuildRequires:  gcc
Suggests:       bash
Suggests:       hyfetch
Suggests:       pciutils

%description
Tintfetch displays operating system, hardware and desktop information using
a native Rust engine with HyFetch color profiles and configurable information
modules. It supports plain text and JSON output. Optional installed external
applications provide additional rendering backends.

%prep
%autosetup -n %{name}-%{version}

%build
export VERSION=%{version}
export RUSTFLAGS="%{build_rustflags}"
%make_build build VERSION=%{version}

%install
install -Dpm0755 build/%{name} %{buildroot}%{_bindir}/%{name}
install -Dpm0644 docs/%{name}.1 %{buildroot}%{_mandir}/man1/%{name}.1
install -Dpm0644 docs/config.conf %{buildroot}%{_docdir}/%{name}/examples/config.conf

%check
%make_build check
sh scripts/smoke.sh

%files
%license LICENSE COPYING THIRD_PARTY_NOTICES
%doc README.md docs/compatibility.md docs/provenance.md
%doc docs/provenance.json docs/assets.sha256
%doc %{_docdir}/%{name}/examples
%{_bindir}/%{name}
%{_mandir}/man1/%{name}.1*

%changelog
* Sat Dec 12 2026 ffgan <ffgandev@gmail.com> - 0.3.7-1
- Build with the Rust crate and vendored dependencies

* Sun Nov 15 2026 ffgan <ffgandev@gmail.com> - 0.3.7-0.4.20261115gita1471ef
- Use the canonical FSF GPL text with current contact information

* Sun Nov 15 2026 ffgan <ffgandev@gmail.com> - 0.3.7-0.3.20261115git26cabf9
- Package the GPL ARM registry with complete input sources and license texts
- Check the cumulative GPL, MIT and BSD expression using Go Vendor Tools
- Include AI assistance disclosure and source-publication verification

* Sun Nov 15 2026 ffgan <ffgandev@gmail.com> - 0.3.7-0.2.20261115git92430d8
- Pin the review source to a public upstream snapshot
- Build with Fedora Go macros and run offline provenance and smoke tests
