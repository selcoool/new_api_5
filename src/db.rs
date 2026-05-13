use actix_files::Files;
use actix_multipart::Multipart;
use actix_web::{
    delete,
    get,
    post,
    put,
    web,
    App,
    HttpResponse,
    HttpServer,
};
use futures_util::StreamExt;
use serde::Serialize;
use sqlx::{
    mysql::MySqlPoolOptions,
    MySqlPool,
};
use std::{
    fs,
    io::Write,
    path::Path,
};
use uuid::Uuid;

/* ================= MODEL ================= */

#[derive(Serialize)]
struct Image {
    id: String,
    image_name: String,
    original_file_name: String,
    image_file: String,
    image_url: String,
}

/* ================= CREATE IMAGE ================= */

#[post("/images")]
async fn create_image(
    pool: web::Data<MySqlPool>,
    mut payload: Multipart,
) -> HttpResponse {

    let mut image_name = String::new();

    let mut original_file_name = String::new();

    let mut saved_file_name = String::new();

    while let Some(item) = payload.next().await {

        let mut field = match item {
            Ok(f) => f,
            Err(_) => {
                return HttpResponse::BadRequest()
                    .body("multipart error");
            }
        };

        let field_name = field
            .name()
            .unwrap_or("")
            .to_string();

        /* TEXT */
        if field_name == "image_name" {

            let mut bytes = Vec::new();

            while let Some(chunk) = field.next().await {

                let data = chunk.unwrap();

                bytes.extend_from_slice(&data);
            }

            image_name = String::from_utf8(bytes)
                .unwrap_or_default();
        }

        /* FILE */
        if field_name == "file" {

            let content = field.content_disposition();

            let filename = content
                .get_filename()
                .unwrap_or("image.png")
                .to_string();

            original_file_name = filename.clone();

            let extension = Path::new(&filename)
                .extension()
                .and_then(|ext| ext.to_str())
                .unwrap_or("png");

            let uuid = Uuid::new_v4().to_string();

            saved_file_name = format!(
                "{}.{}",
                uuid,
                extension
            );

            let filepath = format!(
                "./uploads/{}",
                saved_file_name
            );

            let mut file = fs::File::create(filepath)
                .unwrap();

            while let Some(chunk) = field.next().await {

                let data = chunk.unwrap();

                file.write_all(&data).unwrap();
            }
        }
    }

    if saved_file_name.is_empty() {

        return HttpResponse::BadRequest()
            .body("file required");
    }

    let id = Uuid::new_v4().to_string();

    let result = sqlx::query(
        "
        INSERT INTO images
        (
            id,
            image_name,
            original_file_name,
            image_file
        )

        VALUES (?, ?, ?, ?)
        "
    )
    .bind(&id)
    .bind(&image_name)
    .bind(&original_file_name)
    .bind(&saved_file_name)
    .execute(pool.get_ref())
    .await;

    match result {

        Ok(_) => {

            HttpResponse::Ok().json(
                serde_json::json!({
                    "message": "upload success"
                })
            )
        }

        Err(error) => {

            HttpResponse::BadRequest()
                .body(error.to_string())
        }
    }
}

/* ================= GET ALL ================= */

#[get("/images")]
async fn get_images(
    pool: web::Data<MySqlPool>,
) -> HttpResponse {

    let rows = sqlx::query!(
        "
        SELECT
            id,
            image_name,
            original_file_name,
            image_file

        FROM images
        "
    )
    .fetch_all(pool.get_ref())
    .await
    .unwrap();

    let mut result: Vec<Image> = vec![];

    for row in rows {

        result.push(Image {
            id: row.id,
            image_name: row.image_name,
            original_file_name: row.original_file_name,
            image_file: row.image_file.clone(),
            image_url: format!(
                "http://127.0.0.1:8080/uploads/{}",
                row.image_file
            ),
        });
    }

    HttpResponse::Ok().json(result)
}

/* ================= UPDATE ================= */

#[put("/images/{id}")]
async fn update_image(
    path: web::Path<String>,
    pool: web::Data<MySqlPool>,
    mut payload: Multipart,
) -> HttpResponse {

    let id = path.into_inner();

    let old = sqlx::query!(
        "
        SELECT image_file
        FROM images
        WHERE id = ?
        ",
        id
    )
    .fetch_one(pool.get_ref())
    .await;

    if old.is_err() {

        return HttpResponse::NotFound()
            .body("image not found");
    }

    let old = old.unwrap();

    let mut image_name: Option<String> = None;

    let mut new_file_name: Option<String> = None;

    let mut original_file_name: Option<String> = None;

    while let Some(item) = payload.next().await {

        let mut field = match item {
            Ok(f) => f,
            Err(_) => {
                return HttpResponse::BadRequest()
                    .body("multipart error");
            }
        };

        let field_name = field
            .name()
            .unwrap_or("")
            .to_string();

        /* UPDATE NAME */
        if field_name == "image_name" {

            let mut bytes = Vec::new();

            while let Some(chunk) = field.next().await {

                let data = chunk.unwrap();

                bytes.extend_from_slice(&data);
            }

            image_name = Some(
                String::from_utf8(bytes)
                    .unwrap_or_default()
            );
        }

        /* UPDATE FILE */
        if field_name == "file" {

            let content = field.content_disposition();

            let filename = content
                .get_filename()
                .unwrap_or("image.png")
                .to_string();

            original_file_name = Some(
                filename.clone()
            );

            let extension = Path::new(&filename)
                .extension()
                .and_then(|ext| ext.to_str())
                .unwrap_or("png");

            let uuid = Uuid::new_v4().to_string();

            let saved_name = format!(
                "{}.{}",
                uuid,
                extension
            );

            let filepath = format!(
                "./uploads/{}",
                saved_name
            );

            let mut file = fs::File::create(filepath)
                .unwrap();

            while let Some(chunk) = field.next().await {

                let data = chunk.unwrap();

                file.write_all(&data).unwrap();
            }

            let old_path = format!(
                "./uploads/{}",
                old.image_file
            );

            if Path::new(&old_path).exists() {

                let _ = fs::remove_file(old_path);
            }

            new_file_name = Some(saved_name);
        }
    }

    let final_name = image_name.unwrap_or_default();

    let final_file = new_file_name
        .unwrap_or(old.image_file);

    let final_original = original_file_name
        .unwrap_or("unknown.png".to_string());

    let result = sqlx::query(
        "
        UPDATE images

        SET
            image_name = ?,
            original_file_name = ?,
            image_file = ?

        WHERE id = ?
        "
    )
    .bind(final_name)
    .bind(final_original)
    .bind(final_file)
    .bind(id)
    .execute(pool.get_ref())
    .await;

    match result {

        Ok(_) => {

            HttpResponse::Ok().json(
                serde_json::json!({
                    "message": "update success"
                })
            )
        }

        Err(error) => {

            HttpResponse::BadRequest()
                .body(error.to_string())
        }
    }
}

/* ================= DELETE ================= */

#[delete("/images/{id}")]
async fn delete_image(
    path: web::Path<String>,
    pool: web::Data<MySqlPool>,
) -> HttpResponse {

    let id = path.into_inner();

    let row = sqlx::query!(
        "
        SELECT image_file
        FROM images
        WHERE id = ?
        ",
        id
    )
    .fetch_one(pool.get_ref())
    .await;

    if row.is_err() {

        return HttpResponse::NotFound()
            .body("image not found");
    }

    let row = row.unwrap();

    let filepath = format!(
        "./uploads/{}",
        row.image_file
    );

    if Path::new(&filepath).exists() {

        let _ = fs::remove_file(filepath);
    }

    let result = sqlx::query(
        "
        DELETE FROM images
        WHERE id = ?
        "
    )
    .bind(id)
    .execute(pool.get_ref())
    .await;

    match result {

        Ok(_) => {

            HttpResponse::Ok().json(
                serde_json::json!({
                    "message": "delete success"
                })
            )
        }

        Err(error) => {

            HttpResponse::BadRequest()
                .body(error.to_string())
        }
    }
}

/* ================= MAIN ================= */

#[actix_web::main]
async fn main() -> std::io::Result<()> {

    dotenvy::dotenv().ok();

    fs::create_dir_all("./uploads").unwrap();

    let pool = MySqlPoolOptions::new()
        .connect(
            &std::env::var("DATABASE_URL").unwrap()
        )
        .await
        .unwrap();

    println!("SERVER RUNNING => 8080");

    HttpServer::new(move || {

        App::new()

            .app_data(
                web::Data::new(pool.clone())
            )

            .service(create_image)

            .service(get_images)

            .service(update_image)

            .service(delete_image)

            .service(
                Files::new(
                    "/uploads",
                    "./uploads",
                )
            )
    })
    .bind("127.0.0.1:8080")?
    .run()
    .await
}