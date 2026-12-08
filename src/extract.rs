//! Candidate extraction. The rule agreed in the design session (Q21 option a):
//! a candidate is a **maximal run of exactly six ASCII digits**.
//! Anything else is not a candidate; several different candidates means we bail.

/// The distinct maximal digit runs of length exactly 6, in order of appearance.
/// Exactly one means we have a sign-in code; anything else means bail.
pub fn candidates(body: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let bytes = body.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if !bytes[i].is_ascii_digit() {
            i += 1;
            continue;
        }
        let start = i;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        if i - start != 6 {
            continue;
        }
        let run = &body[start..i];
        if !out.iter().any(|c| c == run) {
            out.push(run.to_string());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_a_plain_microsoft_code() {
        let body =
            "Microsoft: 418932 is your Microsoft verification code. It expires in 15 minutes.";
        assert_eq!(one(body).as_deref(), Some("418932"));
    }

    #[test]
    fn ignores_longer_and_shorter_digit_runs() {
        // 11-digit phone number, 4-digit card tail, 2-digit expiry: no candidate.
        assert_eq!(
            one("Call 0612345678 about card 1234, 15 min").as_deref(),
            None
        );
        // 7 digits is not a code.
        assert_eq!(one("code 1234567").as_deref(), None);
        // 5 digits is not a code.
        assert_eq!(one("code 12345").as_deref(), None);
    }

    #[test]
    fn bails_when_two_different_codes_are_present() {
        let body = "Use 418932, or your backup code 552013.";
        assert_eq!(candidates(body).len(), 2);
        assert_eq!(one(body), None);
    }

    #[test]
    fn repeated_same_code_is_one_candidate() {
        assert_eq!(
            one("Code 418932. Repeat 418932.").as_deref(),
            Some("418932")
        );
    }

    #[test]
    fn code_hugged_by_punctuation_still_counts() {
        assert_eq!(one("[907145]").as_deref(), Some("907145"));
        assert_eq!(one("code:907145.").as_deref(), Some("907145"));
    }

    #[test]
    fn amounts_with_thousands_separators_are_not_codes() {
        assert_eq!(candidates("1,234,567 spent").len(), 0);
    }

    /// The single code of a message, or None when there is not exactly one.
    fn one(body: &str) -> Option<String> {
        let c = candidates(body);
        if c.len() == 1 {
            Some(c[0].clone())
        } else {
            None
        }
    }
}
