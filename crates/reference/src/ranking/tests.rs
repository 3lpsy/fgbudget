use super::*;

#[test]
fn equal_length_candidates_stay_bounded_and_match_exhaustive_ranking() {
    let budget = 48;
    let query = Query::new(
        "Harbor Books",
        Some(-725),
        "2026-11-02".parse().unwrap(),
        Default::default(),
    );
    let mut ranking = Ranking::new(budget);
    let mut exhaustive = Vec::new();
    for index in 0..500 {
        let marker = if index % 7 == 0 { "7.25" } else { "book" };
        let lines: Vec<Passage> = [
            format!("Harbor {marker} {index:03}"),
            format!("Books {index:03}"),
            format!("Harbor Books {index:03}"),
        ]
        .into_iter()
        .map(|text| Passage::new(text, Default::default()))
        .collect();
        for (at, text) in best(&lines, &query, budget).into_iter().enumerate() {
            exhaustive.push((Reverse(query.score(text)), at, index, text.to_owned()));
        }
        ranking.add_document(index, &lines, &query);
    }
    let take = |mut ranked: Vec<(Reverse<u32>, usize, usize, String)>| {
        ranked.sort_unstable();
        let mut remaining = budget;
        ranked
            .into_iter()
            .filter(|row| {
                let chars = row.3.chars().count();
                if chars > remaining {
                    return false;
                }
                remaining -= chars;
                true
            })
            .collect::<Vec<_>>()
    };
    let mut retained = Vec::new();
    for (length, group) in ranking.by_length.into_iter().enumerate().skip(1) {
        assert!(group.len() <= budget / length);
        retained.extend(
            group
                .into_iter()
                .map(|p| (p.score, p.rank, p.document, p.text)),
        );
    }
    assert!(retained.len() < 20, "1500 lines compete for a few lengths");
    assert_eq!(take(retained), take(exhaustive));
}
