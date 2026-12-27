# objc2 missing registry notice

Both registry packages `objc2-core-foundation` and `objc2-system-configuration`
0.3.2 identify source commit `7b1abfd750a2cacaea71d6a56ecfb83cb7de560b` in
their .cargo_vcs_info.json, but omit the workspace license notice.

- LICENSE-upstream.md was obtained with Git from the exact source commit:
  https://github.com/madsmtm/objc2/blob/7b1abfd750a2cacaea71d6a56ecfb83cb7de560b/LICENSE.md
- LICENSE-APACHE-2.0.txt is the canonical text from the Apache Software Foundation:
  https://www.apache.org/licenses/LICENSE-2.0.txt

The upstream notice and the crate manifests explicitly allow Apache-2.0 as one
of three alternatives. The complete upstream notice is preserved, including its
Apple SDK licensing caveat. No Apple SDK file is included in the Alpha archive.
This is notice collection for release candidate testing, not a legal clearance
of redistribution; review the upstream caveat before public macOS publication.
The packaging fallback checks exact crate names, versions, registry source,
repository, licensing expression, VCS commit, crate path and license digests.
Unknown missing licenses still fail the build.
