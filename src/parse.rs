// ─── Parsed Input ─────────────────────────────────────────────────────────

use std::borrow::Cow;
use crate::format::{sanitize_into, sanitize_str};

#[derive(Debug, PartialEq)]
pub struct ParsedInput<'a> {
    pub agent_state: Cow<'a, str>,
    pub used_percentage: f64,
    pub sandbox_enabled: bool,
    pub sandbox_allow_network: bool,
    pub artifact_count: u32,
    pub subagent_count: u32,
    pub task_count: u32,
    pub model_id: Cow<'a, str>,
    pub model_display_name: Cow<'a, str>,
    pub working_dir: Cow<'a, str>,
    pub total_input_tokens: u64,
    pub total_output_tokens: u64,
    pub total_tokens: u64,
    pub context_window_size: u64,
    pub turn_input_tokens: u64,
    pub turn_output_tokens: u64,
    pub gemini_5h_pct: f64,
    pub gemini_weekly_pct: f64,
    pub third_party_5h_pct: f64,
    pub third_party_weekly_pct: f64,
    pub gemini_5h_reset: i64,
    pub gemini_weekly_reset: i64,
    pub third_party_5h_reset: i64,
    pub third_party_weekly_reset: i64,
    pub terminal_width: usize,
    pub version: Cow<'a, str>,
    pub plan_tier: Cow<'a, str>,
    pub email: Cow<'a, str>,
    pub conversation_id: Cow<'a, str>,
    pub product: Cow<'a, str>,
    pub vcs_branch: Cow<'a, str>,
    pub vcs_dirty: bool,
    pub vim_mode: Cow<'a, str>,
    pub cost_total: Cow<'a, str>,
    pub cost_subagent: Cow<'a, str>,
    pub cost_estimated: bool,
}

impl<'a> Default for ParsedInput<'a> {
    fn default() -> Self {
        ParsedInput {
            agent_state: Cow::Borrowed("idle"),
            used_percentage: 0.0,
            sandbox_enabled: false,
            sandbox_allow_network: false,
            artifact_count: 0,
            subagent_count: 0,
            task_count: 0,
            model_id: Cow::Borrowed(""),
            model_display_name: Cow::Borrowed(""),
            working_dir: Cow::Borrowed(""),
            total_input_tokens: 0,
            total_output_tokens: 0,
            total_tokens: 0,
            context_window_size: 0,
            turn_input_tokens: 0,
            turn_output_tokens: 0,
            gemini_5h_pct: -1.0,
            gemini_weekly_pct: -1.0,
            third_party_5h_pct: -1.0,
            third_party_weekly_pct: -1.0,
            gemini_5h_reset: -1,
            gemini_weekly_reset: -1,
            third_party_5h_reset: -1,
            third_party_weekly_reset: -1,
            terminal_width: 80,
            version: Cow::Borrowed(""),
            plan_tier: Cow::Borrowed(""),
            email: Cow::Borrowed(""),
            conversation_id: Cow::Borrowed(""),
            product: Cow::Borrowed(""),
            vcs_branch: Cow::Borrowed(""),
            vcs_dirty: false,
            vim_mode: Cow::Borrowed(""),
            cost_total: Cow::Borrowed(""),
            cost_subagent: Cow::Borrowed(""),
            cost_estimated: false,
        }
    }
}

// ─── Zero-Copy & Smart Unescaping JSON Parser ─────────────────────────────

struct JsonParser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

#[inline]
fn parse_hex4(bytes: &[u8]) -> Option<u16> {
    if bytes.len() < 4 {
        return None;
    }
    let mut val = 0u16;
    for &b in &bytes[..4] {
        let d = match b {
            b'0'..=b'9' => (b - b'0') as u16,
            b'a'..=b'f' => (b - b'a' + 10) as u16,
            b'A'..=b'F' => (b - b'A' + 10) as u16,
            _ => return None,
        };
        val = (val << 4) | d;
    }
    Some(val)
}

fn unescape_json(raw: &str) -> String {
    let bytes = raw.as_bytes();
    let len = bytes.len();
    let mut out = String::with_capacity(len);
    let mut i = 0;
    let mut last_copy = 0;

    while i < len {
        if bytes[i] == b'\\' {
            if last_copy < i {
                out.push_str(&raw[last_copy..i]);
            }
            if i + 1 < len {
                match bytes[i + 1] {
                    b'"' => {
                        out.push('"');
                        i += 2;
                    }
                    b'\\' => {
                        out.push('\\');
                        i += 2;
                    }
                    b'/' => {
                        out.push('/');
                        i += 2;
                    }
                    b'b' => {
                        out.push('\x08');
                        i += 2;
                    }
                    b'f' => {
                        out.push('\x0c');
                        i += 2;
                    }
                    b'n' => {
                        out.push('\n');
                        i += 2;
                    }
                    b'r' => {
                        out.push('\r');
                        i += 2;
                    }
                    b't' => {
                        out.push('\t');
                        i += 2;
                    }
                    b'u' => {
                        if let Some(code) = parse_hex4(&bytes[i + 2..]) {
                            i += 6;
                            if (0xD800..=0xDBFF).contains(&code)
                                && i + 6 <= len
                                && bytes[i] == b'\\'
                                && bytes[i + 1] == b'u'
                            {
                                if let Some(low) = parse_hex4(&bytes[i + 2..]) {
                                    if (0xDC00..=0xDFFF).contains(&low) {
                                        let combined = 0x10000
                                            + (((code - 0xD800) as u32) << 10)
                                            + ((low - 0xDC00) as u32);
                                        if let Some(c) = char::from_u32(combined) {
                                            out.push(c);
                                        }
                                        i += 6;
                                        last_copy = i;
                                        continue;
                                    }
                                }
                            }
                            if let Some(c) = char::from_u32(code as u32) {
                                out.push(c);
                            }
                        } else {
                            out.push('\\');
                            out.push('u');
                            i += 2;
                        }
                    }
                    _ => {
                        out.push('\\');
                        i += 1;
                    }
                }
            } else {
                out.push('\\');
                i += 1;
            }
            last_copy = i;
        } else {
            i += 1;
        }
    }

    if last_copy < len {
        out.push_str(&raw[last_copy..len]);
    }
    out
}

impl<'a> JsonParser<'a> {
    #[inline]
    fn new(input: &'a str) -> Self {
        JsonParser {
            bytes: input.as_bytes(),
            pos: 0,
        }
    }

    #[inline]
    fn skip_whitespace(&mut self) {
        while self.pos < self.bytes.len() {
            match self.bytes[self.pos] {
                b' ' | b'\t' | b'\n' | b'\r' => self.pos += 1,
                _ => break,
            }
        }
    }

    #[inline]
    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    #[inline]
    fn advance(&mut self) {
        self.pos += 1;
    }

    #[inline]
    fn is_null(&mut self) -> bool {
        self.skip_whitespace();
        if self.bytes.get(self.pos..self.pos + 4) == Some(b"null") {
            self.pos += 4;
            true
        } else {
            false
        }
    }

    #[inline]
    fn read_string(&mut self) -> Cow<'a, str> {
        self.skip_whitespace();
        if self.pos >= self.bytes.len() || self.bytes[self.pos] != b'"' {
            return Cow::Borrowed("");
        }
        self.advance();
        let start = self.pos;
        let mut has_escape = false;

        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            if b == b'"' {
                break;
            }
            if b == b'\\' {
                has_escape = true;
                self.pos += 1;
            }
            self.pos += 1;
        }

        let end = self.pos;
        if self.pos < self.bytes.len() {
            self.advance();
        }

        let raw = match std::str::from_utf8(&self.bytes[start..end]) {
            Ok(s) => s,
            Err(_) => return Cow::Borrowed(""),
        };

        if !has_escape {
            Cow::Borrowed(raw)
        } else {
            Cow::Owned(unescape_json(raw))
        }
    }

    #[inline]
    fn read_sanitized_string(&mut self) -> Cow<'a, str> {
        self.skip_whitespace();
        if self.pos >= self.bytes.len() || self.bytes[self.pos] != b'"' {
            return Cow::Borrowed("");
        }
        self.advance();
        let start = self.pos;
        let mut has_escape = false;
        let mut has_ctrl = false;

        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            if b == b'"' {
                break;
            }
            if b == b'\\' {
                has_escape = true;
                self.pos += 1;
            } else if b < 0x20 || b == 0x7F {
                has_ctrl = true;
            }
            self.pos += 1;
        }

        let end = self.pos;
        if self.pos < self.bytes.len() {
            self.advance();
        }

        let raw = match std::str::from_utf8(&self.bytes[start..end]) {
            Ok(s) => s,
            Err(_) => return Cow::Borrowed(""),
        };

        if !has_escape {
            if !has_ctrl {
                Cow::Borrowed(raw)
            } else {
                sanitize_str(raw)
            }
        } else {
            let unescaped = unescape_json(raw);
            if unescaped.as_bytes().iter().any(|&b| b < 0x20 || b == 0x7F) {
                let mut clean = String::with_capacity(unescaped.len());
                sanitize_into(&unescaped, &mut clean);
                Cow::Owned(clean)
            } else {
                Cow::Owned(unescaped)
            }
        }
    }

    #[inline]
    fn read_f64(&mut self) -> f64 {
        self.read_number_str().parse().unwrap_or(0.0)
    }

    #[inline]
    fn read_u64(&mut self) -> u64 {
        self.skip_whitespace();
        let mut val = 0u64;
        let mut has_digits = false;
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            if b.is_ascii_digit() {
                val = val.wrapping_mul(10).wrapping_add((b - b'0') as u64);
                has_digits = true;
                self.pos += 1;
            } else if b == b'.' || b == b'e' || b == b'E' || b == b'+' || b == b'-' {
                // In case of float or other notation, fallback to string parse
                self.pos += 1;
                while self.pos < self.bytes.len() {
                    match self.bytes[self.pos] {
                        b'-' | b'0'..=b'9' | b'.' | b'e' | b'E' | b'+' => self.pos += 1,
                        _ => break,
                    }
                }
                return val;
            } else {
                break;
            }
        }
        if has_digits {
            val
        } else {
            0
        }
    }

    #[inline]
    fn read_u32(&mut self) -> u32 {
        self.read_u64() as u32
    }

    #[inline]
    fn read_i64(&mut self) -> i64 {
        self.skip_whitespace();
        if self.pos >= self.bytes.len() {
            return -1;
        }
        let is_neg = if self.bytes[self.pos] == b'-' {
            self.pos += 1;
            true
        } else {
            false
        };
        let mut val = 0i64;
        let mut has_digits = false;
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            if b.is_ascii_digit() {
                val = val.wrapping_mul(10).wrapping_add((b - b'0') as i64);
                has_digits = true;
                self.pos += 1;
            } else {
                break;
            }
        }
        if !has_digits {
            -1
        } else if is_neg {
            -val
        } else {
            val
        }
    }

    #[inline]
    fn read_number_str(&mut self) -> &'a str {
        self.skip_whitespace();
        let start = self.pos;
        while self.pos < self.bytes.len() {
            match self.bytes[self.pos] {
                b'-' | b'0'..=b'9' | b'.' | b'e' | b'E' | b'+' => self.pos += 1,
                _ => break,
            }
        }
        std::str::from_utf8(&self.bytes[start..self.pos]).unwrap_or("0")
    }

    #[inline]
    fn read_bool(&mut self) -> bool {
        self.skip_whitespace();
        if self.pos >= self.bytes.len() {
            return false;
        }
        if self.bytes[self.pos] == b't' {
            self.pos += 4;
            true
        } else {
            self.pos += 5;
            false
        }
    }

    #[inline]
    fn read_array_len(&mut self) -> u32 {
        self.skip_whitespace();
        self.advance();
        let mut count = 0;
        loop {
            self.skip_whitespace();
            match self.peek() {
                Some(b']') => {
                    self.advance();
                    return count;
                }
                None => return count,
                _ => {}
            }
            self.skip_value();
            count += 1;
            self.skip_whitespace();
            if self.peek() == Some(b',') {
                self.advance();
            }
        }
    }

    fn skip_value(&mut self) {
        self.skip_whitespace();
        match self.peek() {
            Some(b'"') => {
                self.advance();
                while self.pos < self.bytes.len() && self.bytes[self.pos] != b'"' {
                    if self.bytes[self.pos] == b'\\' {
                        self.pos += 1;
                    }
                    self.pos += 1;
                }
                self.advance();
            }
            Some(b'{') => {
                self.advance();
                self.skip_object();
            }
            Some(b'[') => {
                self.advance();
                self.skip_array();
            }
            Some(b't') => {
                self.pos += 4;
            }
            Some(b'f') => {
                self.pos += 5;
            }
            Some(b'n') => {
                self.pos += 4;
            }
            Some(b'-' | b'0'..=b'9') => {
                let _ = self.read_number_str();
            }
            _ => {}
        }
    }

    fn skip_object(&mut self) {
        loop {
            self.skip_whitespace();
            match self.peek() {
                Some(b'}') => {
                    self.advance();
                    return;
                }
                None => return,
                _ => {}
            }
            self.skip_value();
            self.skip_whitespace();
            if self.peek() == Some(b':') {
                self.advance();
                self.skip_value();
            }
            self.skip_whitespace();
            if self.peek() == Some(b',') {
                self.advance();
            }
        }
    }

    fn skip_array(&mut self) {
        loop {
            self.skip_whitespace();
            match self.peek() {
                Some(b']') => {
                    self.advance();
                    return;
                }
                None => return,
                _ => {}
            }
            self.skip_value();
            self.skip_whitespace();
            if self.peek() == Some(b',') {
                self.advance();
            }
        }
    }
}

pub fn parse_input<'a>(json: &'a str) -> ParsedInput<'a> {
    let json = json.trim_start_matches('\u{FEFF}');
    let mut p = JsonParser::new(json);
    p.skip_whitespace();
    if p.peek() != Some(b'{') {
        return ParsedInput::default();
    }
    p.advance();

    let mut input = ParsedInput::default();

    loop {
        p.skip_whitespace();
        match p.peek() {
            None | Some(b'}') => break,
            Some(b'"') => {
                let key = p.read_string();
                p.skip_whitespace();
                if p.peek() == Some(b':') {
                    p.advance();
                } else {
                    continue;
                }
                parse_field(&mut p, &mut input, &key);
                p.skip_whitespace();
                if p.peek() == Some(b',') {
                    p.advance();
                }
            }
            _ => {
                p.skip_value();
                p.skip_whitespace();
                if p.peek() == Some(b',') {
                    p.advance();
                }
            }
        }
    }

    if input.context_window_size == 0 && input.used_percentage > 0.0 {
        let ctx_used = if input.total_tokens > 0 {
            input.total_tokens
        } else if input.total_input_tokens > 0 {
            input.total_input_tokens
        } else {
            input.total_input_tokens + input.total_output_tokens
        };
        if ctx_used > 0 {
            let pct_whole = input.used_percentage.trunc() as u64;
            if pct_whole > 0 {
                input.context_window_size = ctx_used * 100 / pct_whole;
            }
        }
    }

    input
}

fn parse_field<'a>(p: &mut JsonParser<'a>, input: &mut ParsedInput<'a>, key: &str) {
    match key {
        "agent_state" => {
            if !p.is_null() {
                input.agent_state = p.read_sanitized_string();
            }
        }
        "artifact_count" => input.artifact_count = p.read_u32(),
        "task_count" => input.task_count = p.read_u32(),
        "terminal_width" => {
            let w = p.read_u32() as usize;
            if w > 0 {
                input.terminal_width = w;
            }
        }
        "version" => {
            if !p.is_null() {
                input.version = p.read_sanitized_string();
            }
        }
        "plan_tier" => {
            if !p.is_null() {
                input.plan_tier = p.read_sanitized_string();
            }
        }
        "email" => {
            if !p.is_null() {
                input.email = p.read_sanitized_string();
            }
        }
        "conversation_id" => {
            if !p.is_null() {
                input.conversation_id = p.read_sanitized_string();
            }
        }
        "product" => {
            if !p.is_null() {
                input.product = p.read_sanitized_string();
            }
        }
        "cwd" => {
            if !p.is_null() {
                input.working_dir = p.read_sanitized_string();
            }
        }
        "subagents" => {
            if p.is_null() {
                input.subagent_count = 0;
            } else {
                input.subagent_count = p.read_array_len();
            }
        }
        "context_window" => {
            if !p.is_null() {
                parse_context_window(p, input);
            }
        }
        "sandbox" => {
            if !p.is_null() {
                parse_sandbox(p, input);
            }
        }
        "model" => {
            if !p.is_null() {
                parse_model(p, input);
            }
        }
        "quota" => {
            if !p.is_null() {
                parse_quota(p, input);
            }
        }
        "vcs" => {
            if !p.is_null() {
                parse_vcs(p, input);
            }
        }
        "vim" => {
            if !p.is_null() {
                parse_vim(p, input);
            }
        }
        "cost" => {
            if !p.is_null() {
                parse_cost(p, input);
            }
        }
        _ => {
            p.skip_value();
        }
    }
}

fn parse_vim<'a>(p: &mut JsonParser<'a>, input: &mut ParsedInput<'a>) {
    p.skip_whitespace();
    if p.peek() != Some(b'{') {
        p.skip_value();
        return;
    }
    p.advance();
    loop {
        p.skip_whitespace();
        match p.peek() {
            Some(b'}') => {
                p.advance();
                break;
            }
            Some(b'"') => {}
            _ => break,
        }
        let key = p.read_string();
        p.skip_whitespace();
        if p.peek() == Some(b':') {
            p.advance();
        }
        p.skip_whitespace();
        if key == "mode" {
            if p.peek() == Some(b'"') {
                input.vim_mode = p.read_sanitized_string();
            } else {
                p.skip_value();
            }
        } else {
            p.skip_value();
        }
        p.skip_whitespace();
        if p.peek() == Some(b',') {
            p.advance();
        }
    }
}

fn read_cost_value<'a>(p: &mut JsonParser<'a>) -> Cow<'a, str> {
    p.skip_whitespace();
    match p.peek() {
        Some(b'"') => p.read_sanitized_string(),
        Some(b'0'..=b'9' | b'-') => Cow::Borrowed(p.read_number_str()),
        _ => {
            p.skip_value();
            Cow::Borrowed("")
        }
    }
}

fn parse_cost<'a>(p: &mut JsonParser<'a>, input: &mut ParsedInput<'a>) {
    p.skip_whitespace();
    if p.peek() != Some(b'{') {
        p.skip_value();
        return;
    }
    p.advance();
    let mut total_usd: Option<Cow<'a, str>> = None;
    let mut total_cost_usd: Option<Cow<'a, str>> = None;
    loop {
        p.skip_whitespace();
        match p.peek() {
            Some(b'}') => {
                p.advance();
                break;
            }
            Some(b'"') => {}
            _ => break,
        }
        let key = p.read_string();
        p.skip_whitespace();
        if p.peek() == Some(b':') {
            p.advance();
        }
        p.skip_whitespace();
        match key.as_ref() {
            "total_usd" => {
                let val = read_cost_value(p);
                if !val.is_empty() {
                    total_usd = Some(val);
                }
            }
            "total_cost_usd" => {
                let val = read_cost_value(p);
                if !val.is_empty() {
                    total_cost_usd = Some(val);
                }
            }
            "subagent_usd" => {
                input.cost_subagent = read_cost_value(p);
            }
            "estimated" => match p.peek() {
                Some(b'"') => {
                    let s = p.read_string();
                    input.cost_estimated = s == "true";
                }
                Some(b't' | b'f') => {
                    input.cost_estimated = p.read_bool();
                }
                _ => p.skip_value(),
            },
            _ => p.skip_value(),
        }
        p.skip_whitespace();
        if p.peek() == Some(b',') {
            p.advance();
        }
    }
    if let Some(val) = total_usd.or(total_cost_usd) {
        input.cost_total = val;
    }
}

fn parse_vcs<'a>(p: &mut JsonParser<'a>, input: &mut ParsedInput<'a>) {
    p.skip_whitespace();
    p.advance();
    loop {
        p.skip_whitespace();
        if p.peek() != Some(b'"') {
            p.advance();
            break;
        }
        match p.read_string().as_ref() {
            "branch" => {
                p.skip_whitespace();
                p.advance();
                if !p.is_null() {
                    input.vcs_branch = p.read_sanitized_string();
                }
            }
            "dirty" => {
                p.skip_whitespace();
                p.advance();
                input.vcs_dirty = p.read_bool();
            }
            _ => {
                p.skip_whitespace();
                p.advance();
                p.skip_value();
            }
        }
        p.skip_whitespace();
        if p.peek() == Some(b',') {
            p.advance();
        }
    }
}

fn parse_context_window<'a>(p: &mut JsonParser<'a>, input: &mut ParsedInput<'a>) {
    p.skip_whitespace();
    p.advance();
    loop {
        p.skip_whitespace();
        if p.peek() != Some(b'"') {
            p.advance();
            break;
        }
        let key = p.read_string();
        p.skip_whitespace();
        if p.peek() == Some(b':') {
            p.advance();
        }
        match key.as_ref() {
            "used_percentage" => input.used_percentage = p.read_f64(),
            "total_input_tokens" => input.total_input_tokens = p.read_u64(),
            "total_output_tokens" => input.total_output_tokens = p.read_u64(),
            "total_tokens" => input.total_tokens = p.read_u64(),
            "context_window_size" => input.context_window_size = p.read_u64(),
            "current_usage" => {
                p.skip_whitespace();
                p.advance();
                loop {
                    p.skip_whitespace();
                    if p.peek() == Some(b'}') {
                        p.advance();
                        break;
                    }
                    match p.read_string().as_ref() {
                        "input_tokens" => {
                            p.skip_whitespace();
                            p.advance();
                            input.turn_input_tokens = p.read_u64();
                        }
                        "output_tokens" => {
                            p.skip_whitespace();
                            p.advance();
                            input.turn_output_tokens = p.read_u64();
                        }
                        _ => {
                            p.skip_whitespace();
                            p.advance();
                            p.skip_value();
                        }
                    }
                    p.skip_whitespace();
                    if p.peek() == Some(b',') {
                        p.advance();
                    }
                }
            }
            _ => {
                p.skip_value();
            }
        }
        p.skip_whitespace();
        if p.peek() == Some(b',') {
            p.advance();
        }
    }
}

fn parse_sandbox<'a>(p: &mut JsonParser<'a>, input: &mut ParsedInput<'a>) {
    p.skip_whitespace();
    p.advance();
    loop {
        p.skip_whitespace();
        if p.peek() != Some(b'"') {
            p.advance();
            break;
        }
        match p.read_string().as_ref() {
            "enabled" => {
                p.skip_whitespace();
                p.advance();
                input.sandbox_enabled = p.read_bool();
            }
            "allow_network" => {
                p.skip_whitespace();
                p.advance();
                input.sandbox_allow_network = p.read_bool();
            }
            _ => {
                p.skip_whitespace();
                p.advance();
                p.skip_value();
            }
        }
        p.skip_whitespace();
        if p.peek() == Some(b',') {
            p.advance();
        }
    }
}

fn parse_model<'a>(p: &mut JsonParser<'a>, input: &mut ParsedInput<'a>) {
    p.skip_whitespace();
    p.advance();
    loop {
        p.skip_whitespace();
        if p.peek() != Some(b'"') {
            p.advance();
            break;
        }
        match p.read_string().as_ref() {
            "id" => {
                p.skip_whitespace();
                p.advance();
                if !p.is_null() {
                    input.model_id = p.read_sanitized_string();
                }
            }
            "display_name" => {
                p.skip_whitespace();
                p.advance();
                if !p.is_null() {
                    input.model_display_name = p.read_sanitized_string();
                }
            }
            _ => {
                p.skip_whitespace();
                p.advance();
                p.skip_value();
            }
        }
        p.skip_whitespace();
        if p.peek() == Some(b',') {
            p.advance();
        }
    }
}

fn parse_quota<'a>(p: &mut JsonParser<'a>, input: &mut ParsedInput<'a>) {
    p.skip_whitespace();
    p.advance();
    loop {
        p.skip_whitespace();
        if p.peek() != Some(b'"') {
            p.advance();
            break;
        }
        let quota_key = p.read_string();
        p.skip_whitespace();
        p.advance();
        p.skip_whitespace();
        p.advance();
        let mut fraction = -1.0f64;
        let mut reset_sec = -1i64;
        loop {
            p.skip_whitespace();
            if p.peek() != Some(b'"') {
                p.advance();
                break;
            }
            let entry_key = p.read_string();
            p.skip_whitespace();
            p.advance();
            match entry_key.as_ref() {
                "remaining_fraction" => {
                    if !p.is_null() {
                        fraction = p.read_f64();
                    }
                }
                "reset_in_seconds" => {
                    if !p.is_null() {
                        reset_sec = p.read_i64();
                    }
                }
                _ => {
                    p.skip_value();
                }
            }
            p.skip_whitespace();
            if p.peek() == Some(b',') {
                p.advance();
            }
        }
        let pct = if fraction >= 0.0 {
            (fraction * 1000.0).round() / 10.0
        } else {
            -1.0
        };
        match quota_key.as_ref() {
            "gemini-5h" => {
                input.gemini_5h_pct = pct;
                input.gemini_5h_reset = reset_sec;
            }
            "gemini-weekly" => {
                input.gemini_weekly_pct = pct;
                input.gemini_weekly_reset = reset_sec;
            }
            "3p-5h" => {
                input.third_party_5h_pct = pct;
                input.third_party_5h_reset = reset_sec;
            }
            "3p-weekly" => {
                input.third_party_weekly_pct = pct;
                input.third_party_weekly_reset = reset_sec;
            }
            _ => {}
        }
        p.skip_whitespace();
        if p.peek() == Some(b',') {
            p.advance();
        }
    }
}
