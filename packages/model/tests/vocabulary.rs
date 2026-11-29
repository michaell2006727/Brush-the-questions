use brush_model::{Difficulty, QuestionType};

#[test]
fn question_type_wire_values_match_the_shared_client_vocabulary() {
    let cases = [
        (QuestionType::SingleChoice, "single_choice", "单选题"),
        (QuestionType::MultiChoice, "multi_choice", "多选题"),
        (QuestionType::TrueFalse, "true_false", "判断题"),
        (QuestionType::FillBlank, "fill_blank", "填空题"),
        (QuestionType::ShortAnswer, "short_answer", "简答题"),
    ];
    let ts = include_str!("../../shared/src/types.ts");
    for (kind, wire, label) in cases {
        assert_eq!(serde_json::to_value(&kind).unwrap(), wire);
        assert_eq!(
            serde_json::from_str::<QuestionType>(&format!("\"{wire}\"")).unwrap(),
            kind
        );
        assert!(ts.contains(&format!("= '{wire}'")));
        assert_eq!(kind.to_label_cn(), label);
    }
}

#[test]
fn invalid_or_missing_type_is_rejected_instead_of_guessed() {
    for invalid in [r#""unknown""#, "null", "123", r#""单选题""#] {
        assert!(serde_json::from_str::<QuestionType>(invalid).is_err());
    }
    assert!(serde_json::from_str::<Difficulty>(r#""guessed""#).is_err());
}
