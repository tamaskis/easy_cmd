use easy_cmd::AsCommand;
use std::error::Error;

#[test]
fn test_error_converts_to_box_dyn_error() {
    fn f() -> Result<(), Box<dyn Error>> {
        "".run()?;
        Ok(())
    }
    assert!(f().is_err());
}
