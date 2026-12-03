use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug)]
struct Evidence { id: &'static str, version: &'static str }
const DOCS: [Evidence; 4] = [
    Evidence { id: "PHOTO", version: "0.66.1" },
    Evidence { id: "DIAG", version: "0.66.1" },
    Evidence { id: "UPDATE", version: "0.66.4" },
    Evidence { id: "START", version: "0.66.5" },
];
#[derive(Clone, Copy, Debug)]
struct Signal { id: &'static str, keyword: u32, cosine: f64 }
#[derive(Debug, PartialEq)]
enum Decision { Review(&'static str), Clarify, HandOff }

// Dense scores are supplied by Lesson 8 (or synthetic fixtures).
// Every exact-version document must have one valid signal.
// These thresholds are teaching choices, not calibrated confidence.
fn retrieve(version: Option<&str>, signals: &[Signal]) -> Decision {
    let Some(version) = version else { return Decision::Clarify };
    if version.trim().is_empty() { return Decision::Clarify; }
    let eligible: Vec<_> = DOCS.iter().filter(|d| d.version == version).collect();
    if eligible.is_empty() { return Decision::HandOff; }
    let mut by_id = BTreeMap::new();
    for doc in eligible {
        let mut matches = signals.iter().filter(|s| s.id == doc.id);
        let Some(s) = matches.next() else { return Decision::HandOff };
        if matches.next().is_some() || !s.cosine.is_finite() || !(-1.0..=1.0).contains(&s.cosine) {
            return Decision::HandOff;
        }
        by_id.insert(doc.id, *s);
    }
    let mut lexical: Vec<_> = by_id.values().filter(|s| s.keyword >= 2).collect();
    lexical.sort_by(|a,b| b.keyword.cmp(&a.keyword).then(a.id.cmp(b.id)));
    let mut dense: Vec<_> = by_id.values().collect();
    dense.sort_by(|a,b| b.cosine.total_cmp(&a.cosine).then(a.id.cmp(b.id)));
    // Safety gate: a tied top score or a very close semantic lead needs clarification,
    // even if deterministic ID ordering exists for presentation.
    if lexical.len() > 1 && lexical[0].keyword == lexical[1].keyword {
        return Decision::Clarify;
    }
    if dense.len() > 1 && dense[0].cosine >= 0.65 && dense[0].cosine - dense[1].cosine < 0.10 {
        return Decision::Clarify;
    }
    dense.retain(|s| s.cosine >= 0.65);
    if let (Some(a), Some(b)) = (lexical.first(), dense.first()) {
        if a.id != b.id { return Decision::Clarify; }
    }
    let l: Vec<_> = lexical.iter().map(|s| s.id).collect();
    let d: Vec<_> = dense.iter().map(|s| s.id).collect();
    let ranked = rrf(&l, &d);
    match ranked.as_slice() {
        [] => Decision::HandOff,
        [(id, _)] => Decision::Review(*id),
        [(id, score), (_, second), ..] if score - second > 1e-12 => Decision::Review(*id),
        _ => Decision::Clarify,
    }
}

// 1-based rank, k=60. Absent candidates contribute zero.
// Deduplicate before assigning rank, not after.
fn rrf(lexical: &[&'static str], dense: &[&'static str]) -> Vec<(&'static str, f64)> {
    let mut scores = BTreeMap::<&'static str, f64>::new();
    for list in [lexical, dense] {
        let mut seen = BTreeSet::new();
        for (i, id) in list.iter().copied().filter(|id| seen.insert(*id)).enumerate() {
            *scores.entry(id).or_default() += 1.0 / (60.0 + (i + 1) as f64);
        }
    }
    let mut result: Vec<_> = scores.into_iter().collect();
    result.sort_by(|a,b| b.1.total_cmp(&a.1).then(a.0.cmp(b.0)));
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    fn s(id: &'static str, keyword: u32, cosine: f64) -> Signal { Signal { id, keyword, cosine } }
    #[test] fn agreed() { assert_eq!(retrieve(Some("0.66.1"), &[s("PHOTO",3,0.88),s("DIAG",0,0.22)]),Decision::Review("PHOTO")); }
    #[test] fn paraphrase() { assert_eq!(retrieve(Some("0.66.1"), &[s("PHOTO",0,0.83),s("DIAG",0,0.20)]),Decision::Review("PHOTO")); }
    #[test] fn lexical_only() { assert_eq!(retrieve(Some("0.66.1"), &[s("PHOTO",0,0.12),s("DIAG",2,0.29)]),Decision::Review("DIAG")); }
    #[test] fn disagreement() { assert_eq!(retrieve(Some("0.66.1"), &[s("PHOTO",3,0.30),s("DIAG",0,0.88)]),Decision::Clarify); }
    #[test] fn wallpaper() { assert_eq!(retrieve(Some("0.66.1"), &[s("PHOTO",0,0.20),s("DIAG",0,0.14)]),Decision::HandOff); }
    #[test] fn singleton_not_relevant() { assert_eq!(retrieve(Some("0.66.4"), &[s("UPDATE",0,0.10)]),Decision::HandOff); }
    #[test] fn version_filter() { assert_eq!(retrieve(Some("0.66.4"), &[s("PHOTO",9,0.99),s("UPDATE",2,0.80)]),Decision::Review("UPDATE")); }
    #[test] fn no_version() { assert_eq!(retrieve(None,&[]),Decision::Clarify); }
    #[test] fn unsupported_version() { assert_eq!(retrieve(Some("0.99.0"),&[]),Decision::HandOff); }
    #[test] fn lexical_tie() { assert_eq!(retrieve(Some("0.66.1"), &[s("PHOTO",2,0.85),s("DIAG",2,0.10)]),Decision::Clarify); }
    #[test] fn dense_close() { assert_eq!(retrieve(Some("0.66.1"), &[s("PHOTO",3,0.83),s("DIAG",0,0.80)]),Decision::Clarify); }
    #[test] fn near_below_threshold() { assert_eq!(retrieve(Some("0.66.1"), &[s("PHOTO",0,0.66),s("DIAG",0,0.60)]),Decision::Clarify); }
    #[test] fn invalid_signal() { assert_eq!(retrieve(Some("0.66.1"), &[s("PHOTO",3,0.9),s("DIAG",0,f64::NAN)]),Decision::HandOff); }
    #[test] fn missing_signal() { assert_eq!(retrieve(Some("0.66.1"), &[s("PHOTO",3,0.9)]),Decision::HandOff); }
    #[test] fn duplicate_signal() { assert_eq!(retrieve(Some("0.66.4"), &[s("UPDATE",2,0.80),s("UPDATE",2,0.80)]),Decision::HandOff); }
    #[test] fn fusion_dedupes() { assert_eq!(rrf(&["PHOTO","PHOTO","DIAG"], &["DIAG"]), rrf(&["PHOTO","DIAG"], &["DIAG"])); }
    #[test] fn absent_contributes_zero() { assert_eq!(rrf(&["PHOTO"],&[]), vec![("PHOTO",1.0/61.0)]); }
    #[test] fn fusion_agreement() { let r=rrf(&["PHOTO","DIAG"], &["DIAG"]); assert_eq!(r[0].0,"DIAG"); }
    #[test] fn fusion_tie() { let r=rrf(&["PHOTO"], &["DIAG"]); assert!((r[0].1-r[1].1).abs()<1e-12); }
}
