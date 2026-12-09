# Roadmap
## Preview 2
Clean source tree, preserved prior Git history, modular Rust UI/model/planner/discovery/backend. Existing experimental storage, ISO archive and Ventoy integration retained; new build and physical tests pending.
## Next
- Validate Windows CI and standalone installation; verify GPT image creation independently.
- Test the guarded WD storage backend and Ventoy integration on hardware. Fix errors before broadening destructive support.
- Implement actual custom boot dashboard and UEFI/OS handoff; test in VMs. Add keyboard/mouse/controller runtime and adjustable countdown.
- Implement compatible full portable Linux/Windows deployment modules and ARM native/emulated modes; do not treat arbitrary ISOs as installable.
- Add authenticated private-release update flow, checksums/signing, logging, recovery, and licensing audit.
- Declare stable 1.0 only after end-to-end verification.
