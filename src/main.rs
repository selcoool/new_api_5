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
    env,
    fs,
    io::Write,
};
use uuid::Uuid;

/*
========================================
DATABASE

CREATE DATABASE new_api_5;

USE new_api_5;

CREATE TABLE images (

    id VARCHAR(255) PRIMARY KEY,

    image_name VARCHAR(255) NOT NULL,

    original_file_name VARCHAR(255) NOT NULL,

    image_file VARCHAR(255) NOT NULL,

    image_url TEXT NOT NULL
);

========================================
.env

DATABASE_URL=mysql://root:159753@localhost/new_api_5

========================================
Cargo.toml

[package]
name = "new_api_5"
version = "0.1.0"
edition = "2024"

[dependencies]
actix-web = "4"
actix-files = "0.6"
actix-multipart = "0.6"
tokio = { version = "1", features = ["full"] }
serde = { version = "1", features = ["derive"] }
serde_json = "1"
sqlx = { version = "0.7", features = ["mysql", "runtime-tokio", "macros"] }
dotenvy = "0.15"
uuid = { version = "1", features = ["v4"] }
futures-util = "0.3"

========================================
*/

#[derive(Serialize)]
struct Image {

    id: String,

    image_name: String,

    original_file_name: String,

    image_file: String,

    image_url: String,
}

/* ========================================
UPLOAD IMAGE
======================================== */

#[post("/images")]
async fn upload_image(
    pool: web::Data<MySqlPool>,
    mut payload: Multipart,
) -> HttpResponse {

    let mut image_name = String::new();

    let mut original_file_name = String::new();

    let mut saved_file_name = String::new();

    fs::create_dir_all("./uploads")
        .unwrap();

    while let Some(item) = payload.next().await {

        let mut field = item.unwrap();

        let field_name = field
            .name()
            .to_string();

        /* IMAGE NAME */

        if field_name == "image_name" {

            let mut data = Vec::new();

            while let Some(chunk) = field.next().await {

                let chunk = chunk.unwrap();

                data.extend_from_slice(&chunk);
            }

            image_name = String::from_utf8(data)
                .unwrap();
        }

        /* FILE */

        if field_name == "file" {

            let content = field
                .content_disposition();

            let file_name = match content.get_filename() {

                Some(name) => name,

                None => "image.jpg",
            };

            original_file_name = file_name
                .to_string();

            let extension = file_name
                .split(".")
                .last()
                .unwrap_or("jpg");

            let unique_name = format!(
                "{}.{}",
                Uuid::new_v4(),
                extension
            );

            let file_path = format!(
                "./uploads/{}",
                unique_name
            );

            saved_file_name = unique_name;

            let mut file = fs::File::create(file_path)
                .unwrap();

            while let Some(chunk) = field.next().await {

                let data = chunk.unwrap();

                file.write_all(&data)
                    .unwrap();
            }
        }
    }

    if image_name.is_empty() {

        image_name = original_file_name.clone();
    }

    let id = Uuid::new_v4()
        .to_string();

    let image_url = format!(
        "http://127.0.0.1:8080/uploads/{}",
        saved_file_name
    );

    let result = sqlx::query(
        "
        INSERT INTO images
        (
            id,
            image_name,
            original_file_name,
            image_file,
            image_url
        )

        VALUES (?, ?, ?, ?, ?)
        "
    )
    .bind(&id)
    .bind(&image_name)
    .bind(&original_file_name)
    .bind(&saved_file_name)
    .bind(&image_url)
    .execute(pool.get_ref())
    .await;

    match result {

        Ok(_) => {

            let image = Image {

                id,

                image_name,

                original_file_name,

                image_file: saved_file_name,

                image_url,
            };

            HttpResponse::Ok()
                .json(image)
        }

        Err(error) => {

            HttpResponse::BadRequest()
                .body(error.to_string())
        }
    }
}

/* ========================================
GET ALL IMAGES
======================================== */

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
            image_file,
            image_url

        FROM images
        "
    )
    .fetch_all(pool.get_ref())
    .await
    .unwrap();

    let images: Vec<Image> = rows
        .into_iter()
        .map(|row| {

            Image {

                id: row.id,

                image_name: row.image_name,

                original_file_name: row.original_file_name,

                image_file: row.image_file,

                image_url: row.image_url,
            }
        })
        .collect();

    HttpResponse::Ok()
        .json(images)
}

/* ========================================
GET ONE IMAGE
======================================== */

#[get("/images/{id}")]
async fn get_image(
    pool: web::Data<MySqlPool>,
    path: web::Path<String>,
) -> HttpResponse {

    let id = path.into_inner();

    let row = sqlx::query!(
        "
        SELECT
            id,
            image_name,
            original_file_name,
            image_file,
            image_url

        FROM images

        WHERE id = ?
        ",
        id
    )
    .fetch_one(pool.get_ref())
    .await;

    match row {

        Ok(row) => {

            let image = Image {

                id: row.id,

                image_name: row.image_name,

                original_file_name: row.original_file_name,

                image_file: row.image_file,

                image_url: row.image_url,
            };

            HttpResponse::Ok()
                .json(image)
        }

        Err(_) => {

            HttpResponse::NotFound()
                .body("image not found")
        }
    }
}

/* ========================================
UPDATE IMAGE
======================================== */

#[put("/images/{id}")]
async fn update_image(
    pool: web::Data<MySqlPool>,
    path: web::Path<String>,
    mut payload: Multipart,
) -> HttpResponse {

    let id = path.into_inner();

    let old_image = sqlx::query!(
        "
        SELECT
            image_name,
            original_file_name,
            image_file,
            image_url

        FROM images

        WHERE id = ?
        ",
        id
    )
    .fetch_one(pool.get_ref())
    .await;

    if old_image.is_err() {

        return HttpResponse::NotFound()
            .body("image not found");
    }

    let old_image = old_image.unwrap();

    let mut image_name =
        old_image.image_name.clone();

    let mut original_file_name =
        old_image.original_file_name.clone();

    let mut saved_file_name =
        old_image.image_file.clone();

    while let Some(item) = payload.next().await {

        let mut field = item.unwrap();

        let field_name = field
            .name()
            .to_string();

        /* IMAGE NAME */

        if field_name == "image_name" {

            let mut data = Vec::new();

            while let Some(chunk) = field.next().await {

                let chunk = chunk.unwrap();

                data.extend_from_slice(&chunk);
            }

            image_name = String::from_utf8(data)
                .unwrap();
        }

        /* FILE */

        if field_name == "file" {

            let content = field
                .content_disposition();

            let file_name = match content.get_filename() {

                Some(name) => name,

                None => "image.jpg",
            };

            original_file_name = file_name
                .to_string();

            let extension = file_name
                .split(".")
                .last()
                .unwrap_or("jpg");

            let unique_name = format!(
                "{}.{}",
                Uuid::new_v4(),
                extension
            );

            let file_path = format!(
                "./uploads/{}",
                unique_name
            );

            saved_file_name = unique_name.clone();

            let mut file = fs::File::create(file_path)
                .unwrap();

            while let Some(chunk) = field.next().await {

                let data = chunk.unwrap();

                file.write_all(&data)
                    .unwrap();
            }

            /* DELETE OLD FILE */

            let old_path = format!(
                "./uploads/{}",
                old_image.image_file
            );

            let _ = fs::remove_file(old_path);
        }
    }

    let image_url = format!(
        "http://127.0.0.1:8080/uploads/{}",
        saved_file_name
    );

    let result = sqlx::query(
        "
        UPDATE images

        SET
            image_name = ?,
            original_file_name = ?,
            image_file = ?,
            image_url = ?

        WHERE id = ?
        "
    )
    .bind(&image_name)
    .bind(&original_file_name)
    .bind(&saved_file_name)
    .bind(&image_url)
    .bind(&id)
    .execute(pool.get_ref())
    .await;

    match result {

        Ok(_) => {

            let image = Image {

                id,

                image_name,

                original_file_name,

                image_file: saved_file_name,

                image_url,
            };

            HttpResponse::Ok()
                .json(image)
        }

        Err(error) => {

            HttpResponse::BadRequest()
                .body(error.to_string())
        }
    }
}

/* ========================================
DELETE IMAGE
======================================== */

#[delete("/images/{id}")]
async fn delete_image(
    pool: web::Data<MySqlPool>,
    path: web::Path<String>,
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

    let file_path = format!(
        "./uploads/{}",
        row.image_file
    );

    let _ = fs::remove_file(file_path);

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

            HttpResponse::Ok()
                .body("delete success")
        }

        Err(error) => {

            HttpResponse::BadRequest()
                .body(error.to_string())
        }
    }
}

/* ========================================
MAIN
======================================== */

#[actix_web::main]
async fn main() -> std::io::Result<()> {

    dotenvy::dotenv().ok();

    fs::create_dir_all("./uploads")
        .unwrap();

    let database_url = env::var("DATABASE_URL")
        .unwrap();

    let pool = MySqlPoolOptions::new()
        .max_connections(5)
        .connect(&database_url)
        .await
        .unwrap();

    println!("SERVER RUNNING => 8080");

    HttpServer::new(move || {

        App::new()

            .app_data(
                web::Data::new(pool.clone())
            )

            .service(upload_image)

            .service(get_images)

            .service(get_image)

            .service(update_image)

            .service(delete_image)

            .service(

                Files::new(
                    "/uploads",
                    "./uploads",
                )

                .show_files_listing()
            )
    })
    .bind("127.0.0.1:8080")?
    .run()
    .await
}


// use actix_files::Files;
// use actix_multipart::Multipart;
// use actix_web::{
//     delete,
//     get,
//     post,
//     put,
//     web,
//     App,
//     HttpResponse,
//     HttpServer,
// };
// use futures_util::StreamExt;
// use serde::Serialize;
// use sqlx::{
//     mysql::MySqlPoolOptions,
//     MySqlPool,
// };
// use std::{
//     env,
//     fs,
//     io::Write,
// };
// use uuid::Uuid;

// /*
// ========================================
// DATABASE

// CREATE DATABASE new_api_5;

// USE new_api_5;

// CREATE TABLE images (
//     id VARCHAR(255) PRIMARY KEY,
//     image_name VARCHAR(255) NOT NULL,
//     original_file_name VARCHAR(255) NOT NULL,
//     image_file VARCHAR(255) NOT NULL
// );

// ========================================
// .env

// DATABASE_URL=mysql://root:159753@localhost/new_api_5

// ========================================
// Cargo.toml

// [package]
// name = "new_api_5"
// version = "0.1.0"
// edition = "2024"

// [dependencies]
// actix-web = "4"
// actix-files = "0.6"
// actix-multipart = "0.6"
// tokio = { version = "1", features = ["full"] }
// serde = { version = "1", features = ["derive"] }
// serde_json = "1"
// sqlx = { version = "0.7", features = ["mysql", "runtime-tokio", "macros"] }
// dotenvy = "0.15"
// uuid = { version = "1", features = ["v4"] }
// futures-util = "0.3"

// ========================================
// */

// #[derive(Serialize)]
// struct Image {

//     id: String,

//     image_name: String,

//     original_file_name: String,

//     image_file: String,

//     image_url: String,
// }

// /* ========================================
// UPLOAD IMAGE
// ======================================== */

// #[post("/images")]
// async fn upload_image(
//     pool: web::Data<MySqlPool>,
//     mut payload: Multipart,
// ) -> HttpResponse {

//     let mut image_name = String::new();

//     let mut original_file_name = String::new();

//     let mut saved_file_name = String::new();

//     fs::create_dir_all("./uploads")
//         .unwrap();

//     while let Some(item) = payload.next().await {

//         let mut field = item.unwrap();

//         let field_name = field
//             .name()
//             .to_string();

//         /* IMAGE NAME */

//         if field_name == "image_name" {

//             let mut data = Vec::new();

//             while let Some(chunk) = field.next().await {

//                 let chunk = chunk.unwrap();

//                 data.extend_from_slice(&chunk);
//             }

//             image_name = String::from_utf8(data)
//                 .unwrap();
//         }

//         /* FILE */

//         if field_name == "file" {

//             let content = field
//                 .content_disposition();

//             let file_name = match content.get_filename() {

//                 Some(name) => name,

//                 None => "image.jpg",
//             };

//             original_file_name = file_name
//                 .to_string();

//             let extension = file_name
//                 .split(".")
//                 .last()
//                 .unwrap_or("jpg");

//             let unique_name = format!(
//                 "{}.{}",
//                 Uuid::new_v4(),
//                 extension
//             );

//             let file_path = format!(
//                 "./uploads/{}",
//                 unique_name
//             );

//             saved_file_name = unique_name;

//             let mut file = fs::File::create(file_path)
//                 .unwrap();

//             while let Some(chunk) = field.next().await {

//                 let data = chunk.unwrap();

//                 file.write_all(&data)
//                     .unwrap();
//             }
//         }
//     }

//     if image_name.is_empty() {

//         image_name = original_file_name.clone();
//     }

//     let id = Uuid::new_v4()
//         .to_string();

//     let result = sqlx::query(
//         "
//         INSERT INTO images
//         (
//             id,
//             image_name,
//             original_file_name,
//             image_file
//         )

//         VALUES (?, ?, ?, ?)
//         "
//     )
//     .bind(&id)
//     .bind(&image_name)
//     .bind(&original_file_name)
//     .bind(&saved_file_name)
//     .execute(pool.get_ref())
//     .await;

//     match result {

//         Ok(_) => {

//             let image = Image {

//                 id,

//                 image_name,

//                 original_file_name,

//                 image_file: saved_file_name.clone(),

//                 image_url: format!(
//                     "http://127.0.0.1:8080/uploads/{}",
//                     saved_file_name
//                 ),
//             };

//             HttpResponse::Ok()
//                 .json(image)
//         }

//         Err(error) => {

//             HttpResponse::BadRequest()
//                 .body(error.to_string())
//         }
//     }
// }

// /* ========================================
// GET ALL IMAGES
// ======================================== */

// #[get("/images")]
// async fn get_images(
//     pool: web::Data<MySqlPool>,
// ) -> HttpResponse {

//     let rows = sqlx::query!(
//         "
//         SELECT
//             id,
//             image_name,
//             original_file_name,
//             image_file

//         FROM images
//         "
//     )
//     .fetch_all(pool.get_ref())
//     .await
//     .unwrap();

//     let images: Vec<Image> = rows
//         .into_iter()
//         .map(|row| {

//             Image {

//                 id: row.id,

//                 image_name: row.image_name,

//                 original_file_name: row.original_file_name,

//                 image_file: row.image_file.clone(),

//                 image_url: format!(
//                     "http://127.0.0.1:8080/uploads/{}",
//                     row.image_file
//                 ),
//             }
//         })
//         .collect();

//     HttpResponse::Ok()
//         .json(images)
// }

// /* ========================================
// GET ONE IMAGE
// ======================================== */

// #[get("/images/{id}")]
// async fn get_image(
//     pool: web::Data<MySqlPool>,
//     path: web::Path<String>,
// ) -> HttpResponse {

//     let id = path.into_inner();

//     let row = sqlx::query!(
//         "
//         SELECT
//             id,
//             image_name,
//             original_file_name,
//             image_file

//         FROM images

//         WHERE id = ?
//         ",
//         id
//     )
//     .fetch_one(pool.get_ref())
//     .await;

//     match row {

//         Ok(row) => {

//             let image = Image {

//                 id: row.id,

//                 image_name: row.image_name,

//                 original_file_name: row.original_file_name,

//                 image_file: row.image_file.clone(),

//                 image_url: format!(
//                     "http://127.0.0.1:8080/uploads/{}",
//                     row.image_file
//                 ),
//             };

//             HttpResponse::Ok()
//                 .json(image)
//         }

//         Err(_) => {

//             HttpResponse::NotFound()
//                 .body("image not found")
//         }
//     }
// }

// /* ========================================
// UPDATE IMAGE + FILE
// ======================================== */

// #[put("/images/{id}")]
// async fn update_image(
//     pool: web::Data<MySqlPool>,
//     path: web::Path<String>,
//     mut payload: Multipart,
// ) -> HttpResponse {

//     let id = path.into_inner();

//     /* GET OLD IMAGE */

//     let old_image = sqlx::query!(
//         "
//         SELECT
//             image_name,
//             original_file_name,
//             image_file

//         FROM images

//         WHERE id = ?
//         ",
//         id
//     )
//     .fetch_one(pool.get_ref())
//     .await;

//     if old_image.is_err() {

//         return HttpResponse::NotFound()
//             .body("image not found");
//     }

//     let old_image = old_image.unwrap();

//     let mut image_name =
//         old_image.image_name.clone();

//     let mut original_file_name =
//         old_image.original_file_name.clone();

//     let mut saved_file_name =
//         old_image.image_file.clone();

//     let mut has_new_file = false;

//     while let Some(item) = payload.next().await {

//         let mut field = item.unwrap();

//         let field_name = field
//             .name()
//             .to_string();

//         /* IMAGE NAME */

//         if field_name == "image_name" {

//             let mut data = Vec::new();

//             while let Some(chunk) = field.next().await {

//                 let chunk = chunk.unwrap();

//                 data.extend_from_slice(&chunk);
//             }

//             image_name = String::from_utf8(data)
//                 .unwrap();
//         }

//         /* FILE */

//         if field_name == "file" {

//             has_new_file = true;

//             let content = field
//                 .content_disposition();

//             let file_name = match content.get_filename() {

//                 Some(name) => name,

//                 None => "image.jpg",
//             };

//             original_file_name = file_name
//                 .to_string();

//             let extension = file_name
//                 .split(".")
//                 .last()
//                 .unwrap_or("jpg");

//             let unique_name = format!(
//                 "{}.{}",
//                 Uuid::new_v4(),
//                 extension
//             );

//             let file_path = format!(
//                 "./uploads/{}",
//                 unique_name
//             );

//             saved_file_name = unique_name.clone();

//             let mut file = fs::File::create(file_path)
//                 .unwrap();

//             while let Some(chunk) = field.next().await {

//                 let data = chunk.unwrap();

//                 file.write_all(&data)
//                     .unwrap();
//             }

//             /* DELETE OLD FILE */

//             let old_path = format!(
//                 "./uploads/{}",
//                 old_image.image_file
//             );

//             let _ = fs::remove_file(old_path);
//         }
//     }

//     let result = sqlx::query(
//         "
//         UPDATE images

//         SET
//             image_name = ?,
//             original_file_name = ?,
//             image_file = ?

//         WHERE id = ?
//         "
//     )
//     .bind(&image_name)
//     .bind(&original_file_name)
//     .bind(&saved_file_name)
//     .bind(&id)
//     .execute(pool.get_ref())
//     .await;

//     match result {

//         Ok(_) => {

//             let image = Image {

//                 id,

//                 image_name,

//                 original_file_name,

//                 image_file: saved_file_name.clone(),

//                 image_url: format!(
//                     "http://127.0.0.1:8080/uploads/{}",
//                     saved_file_name
//                 ),
//             };

//             HttpResponse::Ok()
//                 .json(image)
//         }

//         Err(error) => {

//             if has_new_file {

//                 let file_path = format!(
//                     "./uploads/{}",
//                     saved_file_name
//                 );

//                 let _ = fs::remove_file(file_path);
//             }

//             HttpResponse::BadRequest()
//                 .body(error.to_string())
//         }
//     }
// }

// /* ========================================
// DELETE IMAGE
// ======================================== */

// #[delete("/images/{id}")]
// async fn delete_image(
//     pool: web::Data<MySqlPool>,
//     path: web::Path<String>,
// ) -> HttpResponse {

//     let id = path.into_inner();

//     let row = sqlx::query!(
//         "
//         SELECT image_file

//         FROM images

//         WHERE id = ?
//         ",
//         id
//     )
//     .fetch_one(pool.get_ref())
//     .await;

//     if row.is_err() {

//         return HttpResponse::NotFound()
//             .body("image not found");
//     }

//     let row = row.unwrap();

//     let file_path = format!(
//         "./uploads/{}",
//         row.image_file
//     );

//     let _ = fs::remove_file(file_path);

//     let result = sqlx::query(
//         "
//         DELETE FROM images

//         WHERE id = ?
//         "
//     )
//     .bind(id)
//     .execute(pool.get_ref())
//     .await;

//     match result {

//         Ok(_) => {

//             HttpResponse::Ok()
//                 .body("delete success")
//         }

//         Err(error) => {

//             HttpResponse::BadRequest()
//                 .body(error.to_string())
//         }
//     }
// }

// /* ========================================
// MAIN
// ======================================== */

// #[actix_web::main]
// async fn main() -> std::io::Result<()> {

//     dotenvy::dotenv().ok();

//     fs::create_dir_all("./uploads")
//         .unwrap();

//     let database_url = env::var("DATABASE_URL")
//         .unwrap();

//     let pool = MySqlPoolOptions::new()
//         .max_connections(5)
//         .connect(&database_url)
//         .await
//         .unwrap();

//     println!("SERVER RUNNING => 8080");

//     HttpServer::new(move || {

//         App::new()

//             .app_data(
//                 web::Data::new(pool.clone())
//             )

//             .service(upload_image)

//             .service(get_images)

//             .service(get_image)

//             .service(update_image)

//             .service(delete_image)

//             .service(

//                 Files::new(
//                     "/uploads",
//                     "./uploads",
//                 )

//                 .show_files_listing()
//             )
//     })
//     .bind("127.0.0.1:8080")?
//     .run()
//     .await
// }







// use actix_files::Files;
// use actix_multipart::Multipart;
// use actix_web::{
//     delete,
//     get,
//     post,
//     put,
//     web,
//     App,
//     HttpResponse,
//     HttpServer,
// };
// use futures_util::StreamExt;
// use serde::{
//     Deserialize,
//     Serialize,
// };
// use sqlx::{
//     mysql::MySqlPoolOptions,
//     MySqlPool,
// };
// use std::{
//     env,
//     fs,
//     io::Write,
// };
// use uuid::Uuid;

// /*
// ========================================
// DATABASE

// CREATE DATABASE new_api_5;

// USE new_api_5;

// CREATE TABLE images (
//     id VARCHAR(255) PRIMARY KEY,
//     image_name VARCHAR(255) NOT NULL,
//     original_file_name VARCHAR(255) NOT NULL,
//     image_file VARCHAR(255) NOT NULL
// );

// ========================================
// .env

// DATABASE_URL=mysql://root:159753@localhost/new_api_5

// ========================================
// Cargo.toml

// [package]
// name = "new_api_5"
// version = "0.1.0"
// edition = "2024"

// [dependencies]
// actix-web = "4"
// actix-files = "0.6"
// actix-multipart = "0.6"
// tokio = { version = "1", features = ["full"] }
// serde = { version = "1", features = ["derive"] }
// serde_json = "1"
// sqlx = { version = "0.7", features = ["mysql", "runtime-tokio", "macros"] }
// dotenvy = "0.15"
// uuid = { version = "1", features = ["v4"] }
// futures-util = "0.3"

// ========================================
// */

// #[derive(Serialize)]
// struct Image {

//     id: String,

//     image_name: String,

//     original_file_name: String,

//     image_file: String,

//     image_url: String,
// }

// #[derive(Deserialize)]
// struct UpdateImageName {

//     image_name: String,
// }

// /* ========================================
// UPLOAD IMAGE
// ======================================== */

// #[post("/images")]
// async fn upload_image(
//     pool: web::Data<MySqlPool>,
//     mut payload: Multipart,
// ) -> HttpResponse {

//     let mut image_name = String::new();

//     let mut original_file_name = String::new();

//     let mut saved_file_name = String::new();

//     fs::create_dir_all("./uploads")
//         .unwrap();

//     while let Some(item) = payload.next().await {

//         let mut field = item.unwrap();

//         let field_name = field
//             .name()
//             .to_string();

//         /* IMAGE NAME */

//         if field_name == "image_name" {

//             let mut data = Vec::new();

//             while let Some(chunk) = field.next().await {

//                 let chunk = chunk.unwrap();

//                 data.extend_from_slice(&chunk);
//             }

//             image_name = String::from_utf8(data)
//                 .unwrap();
//         }

//         /* FILE */

//         if field_name == "file" {

//             let content = field
//                 .content_disposition();

//             let file_name = match content.get_filename() {

//                 Some(name) => name,

//                 None => "image.jpg",
//             };

//             original_file_name = file_name
//                 .to_string();

//             let extension = file_name
//                 .split(".")
//                 .last()
//                 .unwrap_or("jpg");

//             let unique_name = format!(
//                 "{}.{}",
//                 Uuid::new_v4(),
//                 extension
//             );

//             let file_path = format!(
//                 "./uploads/{}",
//                 unique_name
//             );

//             saved_file_name = unique_name;

//             let mut file = fs::File::create(file_path)
//                 .unwrap();

//             while let Some(chunk) = field.next().await {

//                 let data = chunk.unwrap();

//                 file.write_all(&data)
//                     .unwrap();
//             }
//         }
//     }

//     if image_name.is_empty() {

//         image_name = original_file_name.clone();
//     }

//     let id = Uuid::new_v4()
//         .to_string();

//     let result = sqlx::query(
//         "
//         INSERT INTO images
//         (
//             id,
//             image_name,
//             original_file_name,
//             image_file
//         )

//         VALUES (?, ?, ?, ?)
//         "
//     )
//     .bind(&id)
//     .bind(&image_name)
//     .bind(&original_file_name)
//     .bind(&saved_file_name)
//     .execute(pool.get_ref())
//     .await;

//     match result {

//         Ok(_) => {

//             let image = Image {

//                 id,

//                 image_name,

//                 original_file_name,

//                 image_file: saved_file_name.clone(),

//                 image_url: format!(
//                     "http://127.0.0.1:8080/uploads/{}",
//                     saved_file_name
//                 ),
//             };

//             HttpResponse::Ok()
//                 .json(image)
//         }

//         Err(error) => {

//             HttpResponse::BadRequest()
//                 .body(error.to_string())
//         }
//     }
// }

// /* ========================================
// GET ALL IMAGES
// ======================================== */

// #[get("/images")]
// async fn get_images(
//     pool: web::Data<MySqlPool>,
// ) -> HttpResponse {

//     let rows = sqlx::query!(
//         "
//         SELECT
//             id,
//             image_name,
//             original_file_name,
//             image_file

//         FROM images
//         "
//     )
//     .fetch_all(pool.get_ref())
//     .await
//     .unwrap();

//     let images: Vec<Image> = rows
//         .into_iter()
//         .map(|row| {

//             Image {

//                 id: row.id,

//                 image_name: row.image_name,

//                 original_file_name: row.original_file_name,

//                 image_file: row.image_file.clone(),

//                 image_url: format!(
//                     "http://127.0.0.1:8080/uploads/{}",
//                     row.image_file
//                 ),
//             }
//         })
//         .collect();

//     HttpResponse::Ok()
//         .json(images)
// }

// /* ========================================
// GET ONE IMAGE
// ======================================== */

// #[get("/images/{id}")]
// async fn get_image(
//     pool: web::Data<MySqlPool>,
//     path: web::Path<String>,
// ) -> HttpResponse {

//     let id = path.into_inner();

//     let row = sqlx::query!(
//         "
//         SELECT
//             id,
//             image_name,
//             original_file_name,
//             image_file

//         FROM images

//         WHERE id = ?
//         ",
//         id
//     )
//     .fetch_one(pool.get_ref())
//     .await;

//     match row {

//         Ok(row) => {

//             let image = Image {

//                 id: row.id,

//                 image_name: row.image_name,

//                 original_file_name: row.original_file_name,

//                 image_file: row.image_file.clone(),

//                 image_url: format!(
//                     "http://127.0.0.1:8080/uploads/{}",
//                     row.image_file
//                 ),
//             };

//             HttpResponse::Ok()
//                 .json(image)
//         }

//         Err(_) => {

//             HttpResponse::NotFound()
//                 .body("image not found")
//         }
//     }
// }

// /* ========================================
// UPDATE IMAGE NAME
// ======================================== */

// #[put("/images/{id}")]
// async fn update_image_name(
//     pool: web::Data<MySqlPool>,
//     path: web::Path<String>,
//     body: web::Json<UpdateImageName>,
// ) -> HttpResponse {

//     let id = path.into_inner();

//     let result = sqlx::query(
//         "
//         UPDATE images

//         SET image_name = ?

//         WHERE id = ?
//         "
//     )
//     .bind(&body.image_name)
//     .bind(id)
//     .execute(pool.get_ref())
//     .await;

//     match result {

//         Ok(_) => {

//             HttpResponse::Ok()
//                 .body("update success")
//         }

//         Err(error) => {

//             HttpResponse::BadRequest()
//                 .body(error.to_string())
//         }
//     }
// }

// /* ========================================
// DELETE IMAGE
// ======================================== */

// #[delete("/images/{id}")]
// async fn delete_image(
//     pool: web::Data<MySqlPool>,
//     path: web::Path<String>,
// ) -> HttpResponse {

//     let id = path.into_inner();

//     let row = sqlx::query!(
//         "
//         SELECT image_file

//         FROM images

//         WHERE id = ?
//         ",
//         id
//     )
//     .fetch_one(pool.get_ref())
//     .await;

//     if row.is_err() {

//         return HttpResponse::NotFound()
//             .body("image not found");
//     }

//     let row = row.unwrap();

//     let file_path = format!(
//         "./uploads/{}",
//         row.image_file
//     );

//     let _ = fs::remove_file(file_path);

//     let result = sqlx::query(
//         "
//         DELETE FROM images

//         WHERE id = ?
//         "
//     )
//     .bind(id)
//     .execute(pool.get_ref())
//     .await;

//     match result {

//         Ok(_) => {

//             HttpResponse::Ok()
//                 .body("delete success")
//         }

//         Err(error) => {

//             HttpResponse::BadRequest()
//                 .body(error.to_string())
//         }
//     }
// }

// /* ========================================
// MAIN
// ======================================== */

// #[actix_web::main]
// async fn main() -> std::io::Result<()> {

//     dotenvy::dotenv().ok();

//     fs::create_dir_all("./uploads")
//         .unwrap();

//     let database_url = env::var("DATABASE_URL")
//         .unwrap();

//     let pool = MySqlPoolOptions::new()
//         .max_connections(5)
//         .connect(&database_url)
//         .await
//         .unwrap();

//     println!("SERVER RUNNING => 8080");

//     HttpServer::new(move || {

//         App::new()

//             .app_data(
//                 web::Data::new(pool.clone())
//             )

//             .service(upload_image)

//             .service(get_images)

//             .service(get_image)

//             .service(update_image_name)

//             .service(delete_image)

//             .service(

//                 Files::new(
//                     "/uploads",
//                     "./uploads",
//                 )

//                 .show_files_listing()
//             )
//     })
//     .bind("127.0.0.1:8080")?
//     .run()
//     .await
// }