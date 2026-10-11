# Tuning implementation and validation

This work is a development candidate, not a published tuning release. The public download manifest remains on the previously released beta. No CPU/GPU setting, disk layout, firmware option or security setting on the owner's laptop was changed during development.

## Vendor investigation — 9 October 2026

Intel publishes XTU requirements and acknowledges an XTU SDK in its product materials. This repository contains no licensed CPU write SDK, integration headers, redistribution grant or validated adapter. SDK existence is not permission to extract or redistribute XTU components. Intel's normal XTU requirements cover unlocked processors; the owner's i5-11400H does not meet that ordinary requirement. Its firmware voltage capability was not established. Sources: [XTU requirements](https://www.intel.com/content/www/us/en/support/articles/000006636/processors/processor-utilities-and-programs.html), [Intel SDK reference in product material](https://cdrdv2-public.intel.com/790936/14th%20gen%20press%20deck_FINAL.pdf).

AMD's public [Ryzen Master Monitoring SDK](https://www.amd.com/en/developer/ryzen-master-monitoring-sdk.html) is a monitoring integration. Its availability does not establish a supported, redistributable CPU voltage or ratio setter. This project has no licensed AMD CPU write integration. The existing AMD ADLX component controls supported GPU interfaces, not Ryzen CPU settings.

Decision: CPU overclocking and undervolting remain unavailable with “SysCtrl has no supported vendor integration for this control.” Intel integration is first, AMD second, once authorized write interfaces and dedicated hardware are available. No utility UI automation, generic MSR driver, undocumented service calls, firmware bypass or borrowed driver is bundled. Runtime undervolting can also be limited by firmware; newer Intel UVP restrictions must not be inferred for this 11th-generation CPU. [Intel UVP documentation](https://www.intel.com/content/www/us/en/support/articles/000094219/processors.html).

## Implemented behavior

- Windows CPU frequency limits use documented PowrProf APIs for the active power scheme, with separate AC/DC values and both reported processor classes. 0 removes the cap; integer limits are 100–64000 MHz. This is a Windows performance policy, not processor overclocking. [Windows MaxFrequency](https://learn.microsoft.com/en-us/windows-hardware/customize/power-settings/options-for-perf-state-engine-maxfrequency).
- Native requests bind the CPU identity, active scheme and reviewed values. Permissions, confirmation, ranges and current policy are checked before setters. Writes share the disk/GPU mutation lock; the app cannot close during a native mutation.
- Original policy is atomically saved before the first write in `cpu-policy-backups.json` in the app configuration directory. Later changes preserve that original. Restore survives app restart and refuses third-party changes. No profile is applied at startup. Windows itself persists power policies.
- Driver acceptance, policy readback and measured telemetry are distinct. Partial writes attempt restoration only when the active plan and observed values still belong to this operation. Readback failures, external changes or a system crash cannot guarantee automatic restoration. An unreadable history blocks new writes.
- GPU memory clock offset is removed from UI, saved drafts and new native requests. Legacy offset reset remains available. Existing five-slot drafts retain their other fields.
- GPU clock/voltage writes are gated natively and visibly until physical validation exists. NVIDIA power limit and reset remain experimental. CPU voltage/overclocking have no backend. Linux/macOS CPU caps, macOS GPU tuning and WSL tuning remain unavailable with reasons.

## Physical validation matrix

| Configuration / feature | Read-only discovery | Automated fake-driver / UI coverage | Physical writes and stability | Release status |
| --- | --- | --- | --- | --- |
| Windows / Intel CPU frequency cap | Local PowrProf smoke query | AC/DC, classes, bounds, stale plan, restore, partial failure | Not performed | Development only |
| Windows / AMD CPU frequency cap | Needs dedicated PC | Same OS-policy engine tests | Not performed | Development only |
| Windows / Intel CPU overclock and undervolt | CPU identity only | Explicit integration-unavailable state | No SDK or test hardware | Blocked |
| Windows / AMD CPU overclock and undervolt | Needs dedicated PC | Explicit integration-unavailable state | No SDK or test hardware | Blocked |
| Windows / NVIDIA power and reset | RTX 3050 Laptop driver queried read-only | Existing driver tests and UI review tests | Not performed in this work | Experimental; no new release |
| Windows/Linux / NVIDIA clocks | Query-only, where driver exposes them | Bounds, reset, failure/readback; native release gate | Not performed | Writes gated |
| Windows / AMD GPU voltage and clock | Needs dedicated AMD PC | Bounds/steps, terms, readback; native release gate | Not performed | Writes gated |
| Linux/macOS CPU controls | No write backend | Explicit unavailable state | Not performed | Unavailable |

No row is physically validated. Mock tests and WSL do not certify voltage, clocks, power behavior or stability. The existing validation history for older releases remains separate.

## Dedicated-PC protocol and release gates

Automated verification for this candidate: 25 frontend unit tests; 37 full browser workflows and 10 focused tuning workflows; 59 Windows native tests passed with the privileged VHD test deliberately skipped; 60 Linux native tests passed in WSL. Windows/Linux Clippy and Rust formatting checks passed. Six release tests passed, including blocked publication and invalidation after application-source changes. Product configuration and the donation QR's original payload passed validation. The Windows optimized application and Linux native development build compiled; macOS and installers for this candidate were not validated. These results do not change any physical-validation row above.

Use dedicated Intel and AMD systems, supported NVIDIA and AMD GPUs, and both Windows 10/11 where advertised. Record CPU/GPU model, board, firmware, driver, Windows build, security configuration, SDK version and source revision. Keep vendor utility comparisons read-only during SysCtrl writes.

For each exposed control, capture baseline → reviewed change → native setting readback → independent measured behavior → restoration/readback. Repeat five conservative cycles on AC and battery where applicable, idle and fixed-load workloads, application restart and reboot. Verify original per-class AC/DC values and no changes to unrelated policies. Check permissions, missing drivers, rejected ranges, device/plan changes, partial write/reset, missing readback and interrupted helper/app operations. Kernel failure testing belongs on isolated test machines. Stability runs record duration, temperature/throttling, driver resets and WHEA errors; a finite clean run is not a guarantee of stability.

Before any clock/voltage gate is lifted: obtain the licensed vendor integration, validate that exact adapter/device/firmware combination, record reproducible evidence, and retain native rejection for unvalidated combinations. Do not enable all GPUs merely because one device passed. CPU policy settings can be tested in the development build; their policy readback alone is not a release validation result.

Before publishing installers or changing website claims/downloads: complete automated tests/builds, dedicated-PC rows for advertised controls, installer upgrade/restore-history checks, compatibility documentation and signing requirements. Paid activation remains unavailable. Partition relocation, left-side resizing and recovery execution are still separate unfinished work documented in [DISK-MANAGEMENT.md](DISK-MANAGEMENT.md).

Publication is also blocked in `scripts/publish-preview.mjs` by `docs/tuning-release-readiness.json`. Build-only CI remains available. Approval requires a reviewed physical report inside docs and the tested source commit; application-source changes after that commit invalidate approval. Report-only commits may follow it, so the record does not need to contain its own commit hash. This gate is a record of human review, not an automated proof that physical testing occurred. Its current status is blocked.
