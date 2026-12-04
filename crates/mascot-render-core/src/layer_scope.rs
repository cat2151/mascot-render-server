use crate::api::PsdDocument;
use crate::model::LayerKind;

/// `row_index` と同じ group 直下の行範囲 `[start, end)` を返す。group 外なら文書全体。
pub fn exclusive_scope_bounds(document: &PsdDocument, row_index: usize) -> (usize, usize) {
    let Some(group_open_index) = containing_group_open_index(document, row_index) else {
        return (0, document.layers.len());
    };
    let Some(group_close_index) = matching_group_close_index(document, group_open_index) else {
        return (group_open_index + 1, document.layers.len());
    };
    (group_open_index + 1, group_close_index)
}

fn containing_group_open_index(document: &PsdDocument, row_index: usize) -> Option<usize> {
    let mut nested_groups = 0usize;

    for (index, descriptor) in document.layers[..row_index].iter().enumerate().rev() {
        match descriptor.kind {
            LayerKind::GroupClose => nested_groups += 1,
            LayerKind::GroupOpen => {
                if nested_groups == 0 {
                    return Some(index);
                }
                nested_groups -= 1;
            }
            LayerKind::Layer => {}
        }
    }

    None
}

pub(crate) fn matching_group_close_index(
    document: &PsdDocument,
    group_open_index: usize,
) -> Option<usize> {
    let mut nested_groups = 0usize;

    for (index, descriptor) in document
        .layers
        .iter()
        .enumerate()
        .skip(group_open_index + 1)
    {
        match descriptor.kind {
            LayerKind::GroupOpen => nested_groups += 1,
            LayerKind::GroupClose => {
                if nested_groups == 0 {
                    return Some(index);
                }
                nested_groups -= 1;
            }
            LayerKind::Layer => {}
        }
    }

    None
}
