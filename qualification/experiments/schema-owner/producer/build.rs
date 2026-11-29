//! Compile the schema owned by this library.

ic_db::build_schema!(model => build_db_schema);

fn main() -> Result<(), Box<dyn std::error::Error>> {
    build_db_schema()
}
