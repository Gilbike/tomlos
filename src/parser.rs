use std::{
    fs::File,
    io::{self, Read},
};

use crate::toml::{TOML, TOMLValue};

type ParseResult<T> = Result<T, ParseError>;

#[derive(Debug)]
pub enum ParseError {
    WhitespaceInKey,
    KeyNotSpecified,

    CharacterAfterLineEnd,
    NewLineBeforeValueSpecified,

    DottedKeyUnsupported,
    QuotedKeyUnsupported,
}

#[derive(Default)]
pub struct Parser {
    state: ParserState,
    result: TOML,
    buffer: String,
    key_buffer: Option<String>,
}

impl Parser {
    pub fn parse_from_file(&mut self, path: &str) -> io::Result<()> {
        let mut file = File::open(path)?;
        let mut contents = String::new();
        file.read_to_string(&mut contents)?;

        self.parse_from_string(&contents);

        Ok(())
    }

    pub fn parse_from_string(&mut self, contents: &str) -> ParseResult<()> {
        contents
            .chars()
            .try_for_each(|character| self.parse_character(character))?;
        Ok(())
    }

    fn parse_character(&mut self, character: char) -> ParseResult<()> {
        if self.state == ParserState::ExpectingNewLine {
            match character {
                '\n' | '\r' => {}
                _ => return Err(ParseError::CharacterAfterLineEnd),
            }
        }

        match character {
            '\n' | '\r' => self.parse_new_line()?,
            '#' => self.parse_hashmark(),
            ' ' => self.parse_whitespace(),
            '=' => self.parse_equal_sign()?,
            _ => self.parse_ascii(character)?,
        }

        Ok(())
    }

    fn parse_new_line(&mut self) -> ParseResult<()> {
        match self.state {
            ParserState::ExpectingNewLine | ParserState::InComment => {
                self.state = ParserState::ExpectingKey;
                Ok(())
            }

            #[cfg(test)]
            ParserState::TestMode => {
                self.state = ParserState::ExpectingKey;
                Ok(())
            }
            _ => Err(ParseError::NewLineBeforeValueSpecified),
        }
    }

    fn parse_hashmark(&mut self) {
        self.state = ParserState::InComment;
    }

    fn parse_whitespace(&mut self) {
        match self.state {
            ParserState::ExpectingKey => self.state = ParserState::ExpectingEquals,
            _ => {}
        }
    }

    fn parse_equal_sign(&mut self) -> ParseResult<()> {
        match self.state {
            ParserState::ExpectingEquals | ParserState::ExpectingKey => {
                if self.buffer.is_empty() {
                    return Err(ParseError::KeyNotSpecified);
                }

                self.key_buffer = Some(self.buffer.clone());

                self.buffer.clear();

                self.state = ParserState::ExpectingValue;
            }
            _ => {}
        }
        Ok(())
    }

    fn parse_ascii(&mut self, character: char) -> ParseResult<()> {
        // we dont care about comments
        if self.state == ParserState::InComment || !character.is_ascii() {
            return Ok(());
        }

        match character {
            '.' => {
                if self.state == ParserState::ExpectingKey {
                    return Err(ParseError::DottedKeyUnsupported);
                }
            }
            '\'' => {
                if self.state == ParserState::ExpectingKey {
                    return Err(ParseError::QuotedKeyUnsupported);
                }
            }
            '"' => match self.state {
                ParserState::ExpectingKey => return Err(ParseError::QuotedKeyUnsupported),
                // begin of string
                ParserState::ExpectingValue => {
                    self.state = ParserState::InString;
                }
                // end of string
                ParserState::InString => {
                    self.state = ParserState::ExpectingNewLine;

                    let key = self.key_buffer.as_ref().expect("Expected key to be valid");
                    let value = self.buffer.clone();

                    self.result.add_key(key);
                    self.result.add_value(key, TOMLValue::String(value));

                    self.buffer.clear();

                    self.state = ParserState::ExpectingNewLine;
                }
                _ => {}
            },
            _ => match self.state {
                ParserState::ExpectingKey | ParserState::InString => self.buffer.push(character),
                ParserState::ExpectingEquals => return Err(ParseError::WhitespaceInKey),
                _ => {}
            },
        }

        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum ParserState {
    ExpectingKey,
    ExpectingEquals,
    ExpectingValue,
    ExpectingNewLine,

    InComment,
    InString,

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

    // fn parse_character
    mod fn_parse_character {
        use super::*;

        #[test]
        fn character_after_line_end_is_error() {
            let mut parser = Parser::default();
            parser.state = ParserState::ExpectingNewLine;

            let result = parser.parse_character('a');

            assert!(result.is_err());
        }
    }

    // fn parse_new_line
    mod fn_parse_new_line {
        use super::*;

        #[test]
        fn new_line_character_resets_state() {
            let mut parser = Parser::default();
            parser.state = ParserState::ExpectingNewLine;

            parser.parse_new_line().unwrap();

            assert_eq!(parser.state, ParserState::ExpectingKey);
        }

        #[test]
        fn new_line_after_comment_resets_state() {
            let mut parser = Parser::default();
            parser.state = ParserState::InComment;

            parser.parse_new_line().unwrap();

            assert_eq!(parser.state, ParserState::ExpectingKey);
        }
    }

    mod fn_parse_hashmark {}

    mod fn_parse_whitespace {}

    mod fn_parse_equal_sign {}

    // fn parse_ascii
    mod fn_parse_ascii {
        use super::*;

        #[test]
        fn detects_comments() {
            let mut parser = Parser::default();
            parser.state = ParserState::TestMode;

            parser
                .parse_from_string("invalid_toml # toml comment")
                .unwrap();

            assert_eq!(parser.state, ParserState::InComment);
        }

        #[test]
        fn detects_single_key() {
            let mut parser = Parser::default();

            parser.parse_from_string("toml_key").unwrap();

            assert_eq!(&parser.buffer, "toml_key");
        }

        #[test]
        fn detects_multiple_keys() {
            let mut parser = Parser::default();

            parser
                .parse_from_string("toml_key = \"\"\nanother_key = \"\"")
                .unwrap();

            assert_eq!(parser.result.get_keys(), &vec!["toml_key", "another_key"]);
        }

        #[test]
        fn detects_whitespace_in_key() {
            let mut parser = Parser::default();

            let parse_result = parser.parse_from_string("invalid toml key");

            assert!(parse_result.is_err());
        }

        #[test]
        fn detects_missing_key() {
            let mut parser = Parser::default();

            let parse_result = parser.parse_from_string("= invalid toml row");

            assert!(parse_result.is_err());
        }

        #[test]
        fn detects_dotted_key() {
            let mut parser = Parser::default();

            let parse_result = parser.parse_from_string("invalid.tomlo.key = \"content\"");

            assert!(parse_result.is_err());
        }

        #[test]
        fn detects_quoted_key() {
            let mut parser = Parser::default();

            let parse_result = parser.parse_from_string("\"invalid_key\"");

            assert!(parse_result.is_err());
        }

        #[test]
        fn detects_single_quoted_key() {
            let mut parser = Parser::default();

            let parse_result = parser.parse_from_string("\'invalid_key\'");

            assert!(parse_result.is_err());
        }
    }
}
