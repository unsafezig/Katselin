# Virta-selain — Kausala-päätösluonnost (Katselin natiivina Virta-appina)

*Luonnos 1.12.2026. Päätösvalta: Väinö OS (Kausala-25) + Zinux (Phase E web-strategy).*
*Tämä dokumentti ei muuta Kausala-päätöstä — se on esitys sen avaamiseksi.*

## 1. Ristiriita

- Väinö OS `Kotka-roadmap.md §25` (Kausala): **no in-house browser or JS engine, ever**.
  Shipattu web-sisältö v1 = in-house WASM-subset + `blit_u32`, raw pixels, ei HTML/CSS/JS.
- Tämä repo (Servo-fork 0.5.0, täysi moottori + JS + layout + media) on kaikkea sitä,
  mitä Kausala sulki pois.

Natiivi Virta-Katselin vaatii siis tietoisen Kausala-poikkeuksen, ei hiljaista porttia.

## 2. Esitys: Servo capability-häkissä Virta-appina

| Kausala-kriteeri | Servo-vastine |
|---|---|
| Eristys (surface) | Yksi Virta-compositor-surface per webview (`compositor/core.rs`: owner-only draw/read/present, `NotOwner`-negatiivit pysyvät) |
| Capability-granulariteetti | Ei ambient-socketteja: vain `network_abi`-grantin kautta, TLS-only (Karstula-9); ei ambient-FS:ää, vain per-app roots + yksi jaettu grant (Laukaa-12) |
| Crash-containment | Sisältöprosessi kaatuu → sessio + workspace säilyvät (Kausala-gate 4; vastaa servoshellin content-prosessimallia) |
| Revoke | Display/network-grantin revoke → seuraava access denied + näkyvä ilmoitus |
| Offline | Whitelist + Meilisearch-dump + offline-wiki toimivat ilman verkkoa jo nyt |
| Ylläpito | Servo-upstream seuraaminen (0.5 → 0.8, ks. §4 alla) on raskasta — mittaa päivitystyö / release |

## 3. Portti-spike (ei vielä aloitettu)

Uusi portti `ports/virta/` (ei `desktop/`-haarukointia):

1. `PlatformWindow` → Virta-compositor-surface (owner-only, damage-clipattu).
2. Input `input_abi`:sta (Rautalampi-6 + `shortcuts/pointer/touch`-tunnistus), ei `winit`.
3. Network `network_abi`-capabilityn läpi (Karstula-9), TLS-only; whitelist-hook
   pysyy `request_navigation`-tasolla (`base ∪ employer ∪ user`, ks. työnantaja-MVP).
4. QEMU-proof Kausala-gaten mukaan: isolation + blocked-negatiivit + crash + revoke,
   merkit `VIRTA-SELAIN ... OK`, `release-evidence` varmistaa.

Spike ensin: yksi staattinen sivu `blit_u32`-pinnalla vs. Servo-minimisivu samalla
pinnalla — mittaa muisti/käynnistys/kaatumiseristys ennen täyttä porttia.

## 4. Liittymä muihin virtoihin

- **Työnantaja-MVP** (tehty 1.12.2026): `components/kotisatama/whitelist/src/employer.rs`,
  kolmitaso `base ∪ employer ∪ user`, `ProductProfile::Tyonantaja`,
  `servo:tyonantaja/*`-endpointit, `config/employer-whitelist.example.json`.
  Toimii sellaisenaan myös Virta-portissa (sama `kotisatama-whitelist`-crate).
- **Desktop-first**: Windows-CI zippaa nyt myös `config/whitelist.json` +
  `employer-whitelist.example.json` exen viereen; Linux `mach package` koskematon
  (upstream-tiedosto, AGENT.md-sääntö).
- **Upstream 0.5 → 0.8**: `upstream`-remote lisätty + fetch tehty (tagit `v0.6.0`…`v0.8.0`
  ovat `upstream/release/v*`-brancheissa, **eivät** `upstream/main`:ssa).
  Portaittain `upstream/main`:n aikaleimoilla, ei tageilla:
  - Step 1 (~0.6-aika): `b7e3ade7aea` (2026-09-28)
  - Step 2 (~0.7-aika): `8d22e6c5098` (2026-10-05)
  - Step 3 (~0.8/head): `upstream/main` HEAD
  - Merge-base `1a6db6c4ea6` (2026-08-21); upstreamissa 1891 committia sen jälkeen,
    forkissa 193. Konfliktikandidaatteja (molemmat puolet koskeneet): 345 tiedostoa,
    joista 216 patch-herkällä alueella (`components/{net,script,servo,shared,
    constellation,config}`, `servoshell`, `resource_protocol`, `python/servo`).
  - Ennen mergeä: ota `upstream`-puoli `Cargo.toml`-versiossa, lisää takaisin
    `KOTISATAMA-PATCH`-lohkot (`kotisatama-*`, `katselin-consent`), lisää
    `components/svg` membersiin; `Cargo.lock`: ota upstream, sitten `cargo check`.

## 5. Avoimet päätökset (Väinö OS:lle)

1. Sallitaanko täysi moottori Virta-appina Kausala-poikkeuksella, vai pysytäänkö
   WASM-subsetissa (jolloin Katselin ei tule natiivina)?
2. Kuka allekirjoittaa selainpaketin (Mankala-avaimet) ja mikä on päivityskanava?
3. Työnantaja-jakelu: riittääkö paikallinen admin-tiedosto (MVP nyt), vai vaaditaanko
   Ed25519 + `employer_id` + Möykky-jakelu ennen työpaikkakäyttöä?
