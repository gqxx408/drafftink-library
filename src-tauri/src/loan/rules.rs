//! 借阅规则引擎（设计文档 §7.5 校验规则矩阵）

/// 实际可借上限：以读者自身 max_quota 为准（差异化配额），
/// 系统 default_quota 仅作为新建读者的默认值与兜底。
/// 对应 §7.3 的 borrower.max_quota.min(default.max(borrower.max_quota))，化简即 borrower.max_quota。
pub fn effective_quota(borrower_max_quota: i64, default_quota: i64) -> i64 {
    if borrower_max_quota > 0 {
        borrower_max_quota
    } else {
        default_quota.max(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn borrower_quota_takes_priority() {
        assert_eq!(effective_quota(5, 3), 5);
        assert_eq!(effective_quota(2, 10), 2);
    }

    #[test]
    fn zero_quota_falls_back_to_default() {
        assert_eq!(effective_quota(0, 3), 3);
    }
}
