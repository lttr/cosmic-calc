---
created: 2026-05-08
type: plan
status: active
---

# Plan: Currency conversion in cosmic-calc

## Context

cosmic-calc is Rust libcosmic calculator. Today only `meval` math. User want type `300 eur` → `XXX CZK`, `300 czk` → `XXX EUR`, with optional `in <code>` override (e.g. `100 usd in jpy`). Free API, persist cache.

## Decisions (from Q&A)

- API: **Frankfurter** (`api.frankfurter.dev/v1/latest`) — free, no key, ECB-backed, ~30 currencies incl. EUR/CZK/USD.
- Default target: CZK input → EUR; everything else → **CZK**.
- HTTP: **reqwest async** via `cosmic::Task::perform` (UI stays responsive).
- Cache: **persist to disk** (`$XDG_CACHE_HOME/cosmic-calc/rates.json`), TTL 1h per base.

## Parse rule

Regex (case-insensitive): `^\s*([+-]?\d+(?:[.,]\d+)?)\s*([a-z]{3})(?:\s+(?:in|to)\s+([a-z]{3}))?\s*$`

Resolve target if missing:
- src = `CZK` → tgt = `EUR`
- else → tgt = `CZK`

If src == tgt → echo amount, no fetch.

## Files

### `Cargo.toml` — add deps
```toml
reqwest = { version = "0.12", default-features = false, features = ["json", "rustls-tls"] }
serde = { version = "1", features = ["derive"] }
serde_json = "1"
dirs = "5"
```
(libcosmic already pulls tokio runtime; reqwest will use it.)

### `src/currency.rs` — new module
- `pub struct Conversion { amount: f64, from: String, to: String, raw: String }`
- `pub fn parse(input: &str) -> Option<Conversion>` — regex match + target resolve.
- `#[derive(Serialize, Deserialize)] struct CachedBase { fetched_unix: u64, rates: HashMap<String,f64> }`
- `pub type Cache = HashMap<String, CachedBase>` (key = base code uppercase).
- `pub fn cache_path() -> PathBuf` — uses `dirs::cache_dir()` + `"cosmic-calc/rates.json"`.
- `pub fn load_cache() -> Cache` — read file, ignore errors → empty.
- `pub fn save_cache(c: &Cache)` — `create_dir_all` + write atomically.
- `pub async fn fetch_base(base: &str) -> Result<HashMap<String,f64>, String>` — GET `https://api.frankfurter.dev/v1/latest?base={BASE}`, parse `{"rates": {...}}`. Insert `base→1.0` into map for symmetry.
- `pub fn lookup(cache: &Cache, base: &str, ttl_secs: u64) -> Option<&HashMap<String,f64>>` — fresh-check.
- Helper `pub fn fmt_result(value: f64, code: &str) -> String` — reuse `format_num`-like logic, append code.

### `src/app.rs` — wire it up
1. **Allow letters** (line 39): change `ALLOWED` to include `a-zA-Z`. (meval already accepts function names like `sin`, this just lets user *type* them too — net positive.)
2. **Add cache field** to `AppModel`:
   ```rust
   rates: currency::Cache,
   inflight: HashSet<String>,  // bases currently being fetched
   ```
   Init in `init`: `currency::load_cache()`.
3. **New `Message` variants**:
   ```rust
   RatesFetched(String /*base*/, Result<HashMap<String,f64>, String>),
   ```
4. **Refactor `Submit` handler** (currently lines 197–215). New flow:
   - sanitize → store as `expr`
   - if `currency::parse(&expr)` → `Some(c)`:
     - if `c.from == c.to`: push history `{expr, result: fmt_result(c.amount, &c.to)}`, clear input, return.
     - look up `cache[c.from]`. If fresh AND contains `c.to`: compute `c.amount * rate`, push history, clear input.
     - else if not already inflight: insert into `inflight`, return `Task::perform(currency::fetch_base(c.from), move |r| Message::RatesFetched(base, r))`. Leave input intact (like current error path) — user re-presses Enter after fetch lands. *Alternative:* stash `pending: Vec<Conversion>` and auto-complete on `RatesFetched`. **Choose stash** — better UX.
   - else (no currency match) → existing meval branch unchanged.
5. **Handle `RatesFetched`**:
   - On `Ok(rates)`: insert into cache (with `fetched_unix = now`), `save_cache`, drain `pending` matching this base — push results to history. Auto-scroll like Submit does.
   - On `Err(_)`: drop pending for that base silently (keeps current "errors are quiet" UX).
   - Remove from `inflight`.
6. **Pending storage**: add `pending: Vec<currency::Conversion>` to `AppModel`. On Submit when fetch needed: push there + clear input (so user sees input cleared = work in progress; result appears when fetch returns).

## Critical files

- `/home/lukas/code/cosmic-calc/Cargo.toml` — deps
- `/home/lukas/code/cosmic-calc/src/app.rs` — ALLOWED, AppModel fields, Message, update()
- `/home/lukas/code/cosmic-calc/src/currency.rs` — **new**

## Verification

1. `cargo build` — clean compile.
2. `cargo run` — interactive:
   - Type `300 eur` → `7XXX CZK` (first time triggers fetch ~200ms; second time instant from cache).
   - Type `1000 czk` → `~XX EUR`.
   - Type `100 usd in jpy` → JPY result.
   - Type `5 eur in eur` → `5 EUR` no fetch.
   - Type `2+2` → still `4` (meval path untouched).
   - Type `gibberish abc` → input intact (no error toast, current behavior).
   - Disconnect network, fresh base → input clears silently.
3. Check `~/.cache/cosmic-calc/rates.json` exists, valid JSON, multiple bases after several conversions.
4. Restart app → cached rates reused, no immediate fetch for known base within 1h.

## Open questions

1. **Pending entry visibility** — while fetch in flight (~200ms), should history show ghost "300 eur → …" line, or stay silent until result arrives? Plan currently says silent (clear input only). Speak up if you want a placeholder.
2. **Decimal precision** — `format_num` collapses to int when fractional == 0. For currency keep same? Or always 2 decimals (`24.50 CZK`)? Plan currently reuses `format_num`. Banking style would be `format!("{:.2}", v)`.
3. **Aliases** — only ISO codes (`EUR`, `USD`, `CZK`...) or also `€`, `$`, `kč`? Plan = ISO only. Frankfurter list at `/v1/currencies` if you want runtime validation.
