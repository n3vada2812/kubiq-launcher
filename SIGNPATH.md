# Code signing with SignPath (free for open source)

Why: Windows shows "Windows protected your PC / unknown publisher" for Kubiq-Setup.exe because
the installer isn't signed. SignPath Foundation signs open-source projects for free, then
SmartScreen trusts the installer over time.

## What SignPath requires (as of their OSS program rules)
- The source code is **public** under an OSI-approved license (e.g. MIT, GPL-3.0) on GitHub/GitLab.
- Releases are **built by a CI system** (e.g. GitHub Actions) from that public code, not on a PC.
- The project is actively maintained and has a short description + website.
- You apply at https://signpath.org (OSS application form). Only you can do that.

## Decisions only the owner can make first
1. **Make the repository public?** Everything in git becomes visible. Before that:
   - `src-tauri/.keys/` (updater key) is git-ignored. Keep it that way, never commit it.
   - The Azure client ID in `auth.rs` is not a secret (public clients have no secret), fine.
   - Check `for-friend/` and any test data for personal things.
2. **Pick a license** (MIT = simplest; GPL-3.0 = forks must stay open). Note: the Kubiq Client
   bundles LGPL mods and Manrope (OFL); both are fine with either.
3. **GitHub account/repo name** (e.g. `kubiq-launcher`).

## Then (after the owner's OK)
- Add `LICENSE`, a GitHub Actions workflow that builds the NSIS installer on `windows-latest`,
  and the SignPath step (`signpath/github-action-submit-signing-request`).
- Keep the updater signing (`TAURI_SIGNING_PRIVATE_KEY`) as a GitHub secret, never in the repo.
- Point `release.ps1` at the signed artifact.

Until then the website FAQ explains the SmartScreen warning ("Weitere Informationen" →
"Trotzdem ausführen").

## Decisions so far (2026-12-12)
- Owner: the repository may be **public** (GitHub).
- License: **AGPL-3.0-only** (owner chose it 2026-12-12, strongest OSI copyleft; LICENSE file added).
- Repo check done: no secrets in git history (updater key and for-friend/ are git-ignored,
  commits are by "Launcher Dev <dev@launcher.local>").

## Next session (with the GitHub plugin)
1. Create the public repo (name e.g. `kubiq-launcher`) and push **only** `main` (one clean commit, 233 files,
   ~10 MB, no secrets). Never push the local branch `backup-history`.
2. ✅ `.github/workflows/release.yml` written (2026-12-12): windows-latest, Node 24 + Rust, check + tests,
   NSIS build, tag v1.2.3 = GitHub Release; client jar is the committed one; updater key as secret `TAURI_SIGNING_PRIVATE_KEY` (the owner
   pastes it in GitHub → Settings → Secrets; the key file is never uploaded anywhere else).
3. Owner applies at signpath.org with the repo link; after approval add the SignPath step.
