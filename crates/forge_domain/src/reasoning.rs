use derive_setters::Setters;
use serde::{Deserialize, Serialize};

/// Represents a reasoning detail that may be included in the response
#[derive(Debug, Deserialize, Serialize, Clone, PartialEq, Default, Setters)]
#[setters(into)]
pub struct ReasoningDetail {
    pub text: Option<String>,
    pub signature: Option<String>,
    pub data: Option<String>,
    pub id: Option<String>,
    pub format: Option<String>,
    pub index: Option<i32>,
    pub type_of: Option<String>,
}

/// Type alias for partial reasoning (used in streaming)
pub type ReasoningPart = ReasoningDetail;

/// Type alias for complete reasoning
pub type ReasoningFull = ReasoningDetail;

#[derive(Clone, Debug, PartialEq)]
pub enum Reasoning {
    Part(Vec<ReasoningPart>),
    Full(Vec<ReasoningFull>),
}

impl Reasoning {
    pub fn as_partial(&self) -> Option<&Vec<ReasoningPart>> {
        match self {
            Reasoning::Part(parts) => Some(parts),
            Reasoning::Full(_) => None,
        }
    }

    pub fn as_full(&self) -> Option<&Vec<ReasoningFull>> {
        match self {
            Reasoning::Part(_) => None,
            Reasoning::Full(full) => Some(full),
        }
    }

    /// Merges streamed parts into complete reasoning details, in the order in
    /// which they first appear.
    ///
    /// Parts without a type belong together when they have the same index,
    /// because Anthropic numbers its content blocks. Typed parts belong
    /// together when they follow each other, because some providers send the
    /// same index for all of them. A signature ends a text block, and every
    /// encrypted part is a block of its own.
    ///
    /// # Arguments
    ///
    /// * `parts` - The parts of all messages of a stream
    pub fn from_parts(parts: Vec<Vec<ReasoningPart>>) -> Vec<ReasoningFull> {
        let mut grouped = Vec::<(_, Vec<ReasoningPart>)>::new();

        for part in parts.into_iter().flatten() {
            let block = part.index.filter(|_| part.type_of.is_none());
            let key = (part.type_of.clone(), block);
            let group = if part.type_of.is_none() {
                grouped.iter_mut().find(|(existing, _)| *existing == key)
            } else {
                grouped
                    .last_mut()
                    .filter(|(existing, group)| *existing == key && !is_complete(group))
            };
            match group {
                Some((_, group)) => group.push(part),
                None => grouped.push((key, vec![part])),
            }
        }

        grouped
            .into_iter()
            .filter_map(|((type_key, _), parts)| {
                // Merge text from all parts
                let text = parts
                    .iter()
                    .filter_map(|p| p.text.as_deref())
                    .collect::<String>();

                // Get first non-empty value for each field
                let signature = parts.iter().find_map(|p| {
                    p.signature
                        .as_deref()
                        .filter(|s| !s.is_empty())
                        .map(String::from)
                });
                let data = parts.iter().find_map(|p| {
                    p.data
                        .as_deref()
                        .filter(|s| !s.is_empty())
                        .map(String::from)
                });
                let id = parts
                    .iter()
                    .find_map(|p| p.id.as_deref().filter(|s| !s.is_empty()).map(String::from));
                let format = parts.iter().find_map(|p| {
                    p.format
                        .as_deref()
                        .filter(|s| !s.is_empty())
                        .map(String::from)
                });
                let index = parts.iter().find_map(|p| p.index);

                // Only include if at least one field has data
                if text.is_empty() && signature.is_none() && data.is_none() {
                    return None;
                }

                Some(ReasoningFull {
                    text: (!text.is_empty()).then_some(text),
                    signature,
                    data,
                    id,
                    format,
                    index,
                    type_of: type_key,
                })
            })
            .collect()
    }
}

/// Returns whether a block of typed parts is signed or encrypted, so that no
/// further part belongs to it.
fn is_complete(parts: &[ReasoningPart]) -> bool {
    let has_value = |value: &Option<String>| value.as_deref().is_some_and(|v| !v.is_empty());
    parts
        .iter()
        .any(|part| has_value(&part.signature) || has_value(&part.data))
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;

    use super::*;

    #[test]
    fn test_reasoning_detail_from_parts_groups_by_type() {
        // Create a fixture with parts of different types across streaming
        // deltas
        let fixture = vec![
            // First delta: reasoning.text
            vec![ReasoningPart {
                type_of: Some("reasoning.text".to_string()),
                text: Some("Part 1 ".to_string()),
                ..Default::default()
            }],
            // Second delta: reasoning.text continues
            vec![ReasoningPart {
                type_of: Some("reasoning.text".to_string()),
                text: Some("Part 2".to_string()),
                ..Default::default()
            }],
            // Third delta: reasoning.encrypted appears
            vec![ReasoningPart {
                type_of: Some("reasoning.encrypted".to_string()),
                data: Some("encrypted_data".to_string()),
                id: Some("tool_call_id".to_string()),
                ..Default::default()
            }],
        ];

        // Execute the function to get the actual result
        let actual = Reasoning::from_parts(fixture);

        // Both types should be separate entries
        assert_eq!(actual.len(), 2);

        // Find each type
        let text_entry = actual
            .iter()
            .find(|r| r.type_of == Some("reasoning.text".to_string()))
            .expect("Should have reasoning.text entry");
        let encrypted_entry = actual
            .iter()
            .find(|r| r.type_of == Some("reasoning.encrypted".to_string()))
            .expect("Should have reasoning.encrypted entry");

        // Verify text entry has merged text
        assert_eq!(text_entry.text, Some("Part 1 Part 2".to_string()));

        // Verify encrypted entry has data and id
        assert_eq!(encrypted_entry.data, Some("encrypted_data".to_string()));
        assert_eq!(encrypted_entry.id, Some("tool_call_id".to_string()));
    }

    #[test]
    fn test_reasoning_detail_from_parts_keeps_typed_blocks_separate() {
        let text = || ReasoningPart::default().type_of("reasoning.text".to_string());
        let encrypted = || ReasoningPart::default().type_of("reasoning.encrypted".to_string());
        let summary = || ReasoningPart::default().type_of("reasoning.summary".to_string());
        let fixture = vec![
            vec![summary().index(0).text("sum".to_string())],
            vec![summary().index(0).text("mary".to_string())],
            vec![text().index(0).text("o".to_string())],
            vec![text().index(0).text("ne".to_string())],
            vec![text().index(0).signature("S1".to_string())],
            vec![
                text().index(0).text("two".to_string()),
                text().index(0).signature("S2".to_string()),
            ],
            vec![encrypted().index(0).data("E1".to_string())],
            vec![encrypted().index(0).data("E2".to_string())],
            vec![text().index(0).text("three".to_string())],
        ];

        let actual = Reasoning::from_parts(fixture);

        let expected = vec![
            summary().index(0).text("summary".to_string()),
            text()
                .index(0)
                .text("one".to_string())
                .signature("S1".to_string()),
            text()
                .index(0)
                .text("two".to_string())
                .signature("S2".to_string()),
            encrypted().index(0).data("E1".to_string()),
            encrypted().index(0).data("E2".to_string()),
            text().index(0).text("three".to_string()),
        ];
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_reasoning_detail_from_parts_with_none_values() {
        // Create a fixture with some None values
        let fixture = vec![
            vec![ReasoningPart {
                text: Some("a-text".to_string()),
                signature: None,
                ..Default::default()
            }],
            vec![ReasoningPart {
                text: None,
                signature: Some("b-sig".to_string()),
                ..Default::default()
            }],
            vec![ReasoningPart {
                text: Some("b-test".to_string()),
                signature: None,
                ..Default::default()
            }],
        ];

        // Execute the function to get the actual result
        let actual = Reasoning::from_parts(fixture);

        // Define the expected result
        let expected = vec![ReasoningFull {
            text: Some("a-textb-test".to_string()),
            signature: Some("b-sig".to_string()),
            ..Default::default()
        }];

        // Assert that the actual result matches the expected result
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_reasoning_detail_from_empty_parts() {
        // Empty fixture
        let fixture: Vec<Vec<ReasoningPart>> = vec![];

        // Execute the function to get the actual result
        let actual = Reasoning::from_parts(fixture);

        // Define the expected result - should be an empty vector
        let expected: Vec<ReasoningFull> = vec![];

        // Assert that the actual result matches the expected result
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_reasoning_detail_from_parts_keeps_untyped_blocks_separate() {
        let fixture = vec![
            vec![ReasoningPart::default().index(0).text("plan ".to_string())],
            vec![ReasoningPart::default().index(0).text("one".to_string())],
            vec![
                ReasoningPart::default()
                    .index(0)
                    .signature("SIG1".to_string()),
            ],
            vec![
                ReasoningPart::default()
                    .index(1)
                    .data("ENCRYPTED".to_string()),
            ],
            vec![
                ReasoningPart::default()
                    .index(2)
                    .signature("SIG2".to_string()),
            ],
        ];

        let actual = Reasoning::from_parts(fixture);

        let expected = vec![
            ReasoningFull::default()
                .index(0)
                .text("plan one".to_string())
                .signature("SIG1".to_string()),
            ReasoningFull::default()
                .index(1)
                .data("ENCRYPTED".to_string()),
            ReasoningFull::default()
                .index(2)
                .signature("SIG2".to_string()),
        ];
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_reasoning_detail_from_parts_merges_typed_parts_with_different_indexes() {
        let part = || ReasoningPart::default().type_of("reasoning.text".to_string());
        let fixture = vec![
            vec![part().index(0).text("a".to_string())],
            vec![part().index(1).text("b".to_string())],
        ];

        let actual = Reasoning::from_parts(fixture);

        let expected = vec![part().index(0).text("ab".to_string())];
        assert_eq!(actual, expected);
    }
}
