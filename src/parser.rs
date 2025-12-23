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
    pub fn parse_from_file(&mut self, path: &str) -> io::Result<&TOML> {
        let mut file = File::open(path)?;
        let mut contents = String::new();
        file.read_to_string(&mut contents)?;

        self.parse_from_string(&contents);

        Ok(&self.result)
    }

    pub fn parse_from_string(&mut self, contents: &str) -> ParseResult<&TOML> {
        contents
            .chars()
            .try_for_each(|character| self.parse_character(character))?;
        Ok(&self.result)
    }

    fn parse_character(&mut self, character: char) -> ParseResult<()> {
        if self.state == ParserState::ExpectingNewLine {
            match character {
                '\n' | '\r' => {}
                '#' => {} // there still can be comments after the line ends
                _ => return Err(ParseError::CharacterAfterLineEnd),
            }
        }

        match character {
            '\n' | '\r' => self.parse_new_line()?,
            '#' => self.parse_hashmark()?,
            ' ' => self.parse_whitespace()?,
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

    fn parse_hashmark(&mut self) -> ParseResult<()> {
        self.state = ParserState::InComment;

        Ok(())
    }

    fn parse_whitespace(&mut self) -> ParseResult<()> {
        match self.state {
            ParserState::ExpectingKey => self.state = ParserState::ExpectingEquals,
            ParserState::InString => self.buffer.push(' '),
            _ => {}
        }

        Ok(())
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
        fn fails_if_line_ended() {
            let mut parser = Parser::default();
            parser.state = ParserState::ExpectingNewLine;

            let result = parser.parse_character('a');

            assert!(result.is_err());
        }

        #[test]
        fn accepts_new_line_after_line_end() {
            let mut parser = Parser::default();
            parser.state = ParserState::ExpectingNewLine;

            let result = parser.parse_character('\n');

            assert!(result.is_ok());
        }

        #[test]
        fn accepts_comment_after_line_end() {
            let mut parser = Parser::default();
            parser.state = ParserState::ExpectingNewLine;

            let result = parser.parse_character('#');

            assert!(result.is_ok());
        }
    }

    // fn parse_new_line
    mod fn_parse_new_line {
        use super::*;

        #[test]
        fn character_resets_state() {
            let mut parser = Parser::default();
            parser.state = ParserState::ExpectingNewLine;

            parser.parse_new_line().unwrap();

            assert_eq!(parser.state, ParserState::ExpectingKey);
        }

        #[test]
        fn after_comment_resets_state() {
            let mut parser = Parser::default();
            parser.state = ParserState::InComment;

            parser.parse_new_line().unwrap();

            assert_eq!(parser.state, ParserState::ExpectingKey);
        }

        #[test]
        fn fails_if_line_not_complete() {
            let mut parser = Parser::default();
            parser.state = ParserState::ExpectingValue;

            let result = parser.parse_new_line();

            assert!(result.is_err());
        }
    }

    mod fn_parse_hashmark {
        use super::*;

        #[test]
        fn changes_state_to_comment_at_line_end() {
            let mut parser = Parser::default();
            parser.state = ParserState::ExpectingNewLine;

            parser.parse_hashmark().unwrap();

            assert_eq!(parser.state, ParserState::InComment);
        }

        #[test]
        fn changes_state_to_comment_at_empty_line() {
            let mut parser = Parser::default();
            parser.state = ParserState::ExpectingKey;
            // the buffer is empty, so the line is empty

            parser.parse_hashmark().unwrap();

            assert_eq!(parser.state, ParserState::InComment);
        }

        #[test]
        fn fails_if_line_is_incomplete_on_value() {
            let mut parser = Parser::default();
            parser.state = ParserState::ExpectingValue;

            let result = parser.parse_hashmark();

            assert!(result.is_err());
        }

        #[test]
        fn fails_if_line_is_incomplete_on_key() {
            let mut parser = Parser::default();
            parser.state = ParserState::ExpectingKey;
            parser.buffer = String::from("key"); // the key is already started

            let result = parser.parse_hashmark();

            assert!(result.is_err());
        }
    }

    mod fn_parse_whitespace {
        use super::*;

        #[test]
        fn changes_state_from_key() {
            let mut parser = Parser::default();
            parser.state = ParserState::ExpectingKey;

            parser.parse_whitespace().unwrap();

            assert_eq!(parser.state, ParserState::ExpectingEquals);
        }
    }

    mod fn_parse_equal_sign {
        use super::*;

        #[test]
        fn changes_state_to_value() {
            let mut parser = Parser::default();
            parser.state = ParserState::ExpectingEquals;
            parser.buffer = String::from("key");

            parser.parse_equal_sign().unwrap();

            assert_eq!(parser.state, ParserState::ExpectingValue);
        }

        #[test]
        fn fails_if_key_is_empty() {
            let mut parser = Parser::default();
            parser.state = ParserState::ExpectingEquals;
            // empty buffer should cause ParserError::KeyNotSpecified

            let result = parser.parse_equal_sign();

            assert!(result.is_err());
        }
    }

    // fn parse_ascii
    mod fn_parse_ascii {
        use super::*;

        #[test]
        fn fails_if_dot_in_key() {
            let mut parser = Parser::default();
            parser.state = ParserState::ExpectingKey;

            let result = parser.parse_ascii('.');

            assert!(result.is_err());
        }

        #[test]
        fn fails_if_quote_in_key() {
            let mut parser = Parser::default();
            parser.state = ParserState::ExpectingKey;

            let result = parser.parse_ascii('\'');

            assert!(result.is_err());
        }

        #[test]
        fn fails_if_double_quote_in_key() {
            let mut parser = Parser::default();
            parser.state = ParserState::ExpectingKey;

            let result = parser.parse_ascii('"');

            assert!(result.is_err());
        }

        #[test]
        fn enters_string_with_double_quote() {
            let mut parser = Parser::default();
            parser.state = ParserState::ExpectingValue;

            parser.parse_ascii('"').unwrap();

            assert_eq!(parser.state, ParserState::InString);
        }

        #[test]
        fn saves_string_on_double_quote() {
            let mut parser = Parser::default();
            parser.state = ParserState::InString;
            parser.key_buffer = Some(String::from("test_key"));
            parser.buffer = String::from("test value");

            parser.parse_ascii('"').unwrap();
            let value_result = parser.result.get_value("test_key");

            assert!(value_result.is_some());
            // TODO: ADD TOMLVALUE EXTRACTION
        }

        #[test]
        fn pushes_character_to_key_buffer() {
            let mut parser = Parser::default();
            parser.state = ParserState::ExpectingKey;
            parser.buffer = String::from("a");

            parser.parse_ascii('b').unwrap();

            assert_eq!(parser.buffer, String::from("ab"));
        }

        #[test]
        fn pushes_character_to_string_value() {
            let mut parser = Parser::default();
            parser.state = ParserState::InString;
            parser.buffer = String::from("a");

            parser.parse_ascii('b').unwrap();

            assert_eq!(parser.buffer, String::from("ab"));
        }

        #[test]
        fn fails_if_expecting_equals_but_gets_character() {
            let mut parser = Parser::default();
            parser.state = ParserState::ExpectingEquals;

            let result = parser.parse_ascii('b');

            assert!(result.is_err());
        }

        // #[test]
        // fn detects_comments() {
        //     let mut parser = Parser::default();
        //     parser.state = ParserState::TestMode;

        //     parser
        //         .parse_from_string("invalid_toml # toml comment")
        //         .unwrap();

        //     assert_eq!(parser.state, ParserState::InComment);
        // }

        // #[test]
        // fn detects_single_key() {
        //     let mut parser = Parser::default();

        //     parser.parse_from_string("toml_key").unwrap();

        //     assert_eq!(&parser.buffer, "toml_key");
        // }

        // #[test]
        // fn detects_multiple_keys() {
        //     let mut parser = Parser::default();

        //     parser
        //         .parse_from_string("toml_key = \"\"\nanother_key = \"\"")
        //         .unwrap();

        //     assert_eq!(parser.result.get_keys(), &vec!["toml_key", "another_key"]);
        // }

        // #[test]
        // fn detects_whitespace_in_key() {
        //     let mut parser = Parser::default();

        //     let parse_result = parser.parse_from_string("invalid toml key");

        //     assert!(parse_result.is_err());
        // }

        // #[test]
        // fn detects_missing_key() {
        //     let mut parser = Parser::default();

        //     let parse_result = parser.parse_from_string("= invalid toml row");

        //     assert!(parse_result.is_err());
        // }

        // #[test]
        // fn detects_dotted_key() {
        //     let mut parser = Parser::default();

        //     let parse_result = parser.parse_from_string("invalid.tomlo.key = \"content\"");

        //     assert!(parse_result.is_err());
        // }

        // #[test]
        // fn detects_quoted_key() {
        //     let mut parser = Parser::default();

        //     let parse_result = parser.parse_from_string("\"invalid_key\"");

        //     assert!(parse_result.is_err());
        // }

        // #[test]
        // fn detects_single_quoted_key() {
        //     let mut parser = Parser::default();

        //     let parse_result = parser.parse_from_string("\'invalid_key\'");

        //     assert!(parse_result.is_err());
        // }
    }
}
