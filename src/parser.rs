use std::{
    fs::File,
    io::{self, Read},
};

#[derive(Default)]
pub struct Parser {
    state: ParserState,
}

impl Parser {
    pub fn parse_from_file(&mut self, path: &str) -> io::Result<()> {
        let mut file = File::open(path)?;
        let mut contents = String::new();
        file.read_to_string(&mut contents)?;

        self.parse_from_string(&contents);

        Ok(())
    }

    pub fn parse_from_string(&mut self, contents: &str) {
        contents.chars().for_each(|character| match character {
            '\n' | '\r' => self.parse_new_line(),
            _ => self.parse_ascii(character),
        });
    }

    fn parse_new_line(&mut self) {
        self.state = ParserState::ExpectingKey;
    }

    fn parse_ascii(&mut self, character: char) {
        // we dont care about comments
        if self.state == ParserState::InComment {
            return;
        }

        match character {
            '#' => self.state = ParserState::InComment,
            _ => println!("{}", character),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum ParserState {
    ExpectingKey,
    InComment,

    #[cfg(test)]
    TestMode,
}

impl Default for ParserState {
    fn default() -> Self {
        Self::ExpectingKey
    }
}

#[cfg(test)]
mod test {
    use super::*;

    // fn parse_new_line
    #[test]
    fn new_line_character_resets_state() {
        let mut parser = Parser::default();
        parser.state = ParserState::TestMode;

        parser.parse_from_string("invalid_toml\n");

        assert_eq!(parser.state, ParserState::ExpectingKey);
    }

    #[test]
    fn new_line_after_comment_resets_state() {
        let mut parser = Parser::default();

        parser.parse_from_string("# toml comment\n");

        assert_eq!(parser.state, ParserState::ExpectingKey);
    }

    // fn parse_ascii
    #[test]
    fn detects_comments() {
        let mut parser = Parser::default();
        parser.state = ParserState::TestMode;

        parser.parse_from_string("invalid_toml # toml comment");

        assert_eq!(parser.state, ParserState::InComment);
    }
}
