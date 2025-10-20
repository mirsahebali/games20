#![allow(dead_code)]
#![allow(unused)]

use raylib::{ffi::Texture, prelude::*};

const ASPECT_RATIO: f32 = 16.0 / 9.0;
const WINDOW_WIDTH: i32 = 800;
const WINDOW_HEIGHT: i32 = (WINDOW_WIDTH as f32 / ASPECT_RATIO) as i32;
const FRAME_SPEED: f32 = 0.2;
const GRAVITY: f32 = 100.0;
const MAX_PIPES_PER_SCENE: i32 = 8;
const DEBUG: bool = true;
const BG_POS_VELOCITY: f32 = 20.0;
const PLAYER_ERR_OFFSET: f32 = 14.0;

#[derive(Debug)]
struct GameState {
    bird_sequence_len: usize,
    current_frame_timer: f32,
    current_frame_index: usize,
    bird_angle: f32,
    bird_pos_rect: Rectangle,
    pipes_pos_bottom: Vec<(i32, Vector2)>,
    pipes_pos_top: Vec<(i32, Vector2)>,
    initial_velocity: f32,
    final_velocity: f32,
    bg_pos: Vector2,
    paused: bool,
    game_over: bool,
    score: u32,
}

impl GameState {
    fn new(
        initial_velocity: f32,
        bird_sequence_len: usize,
        green_pipe_texture: &Texture2D,
        red_bird_texture: &Texture2D,
    ) -> Self {
        Self {
            bird_sequence_len,
            current_frame_timer: 0.0,
            current_frame_index: 0,
            bird_angle: 0.0,
            bird_pos_rect: Rectangle::new(
                (WINDOW_WIDTH as f32 / 3.0) - red_bird_texture.width as f32,
                WINDOW_HEIGHT as f32 / 2.0,
                red_bird_texture.width as f32,
                red_bird_texture.height as f32,
            ),
            pipes_pos_bottom: (0..MAX_PIPES_PER_SCENE)
                .map(|i| -> (i32, Vector2) {
                    (
                        i,
                        Vector2::new(
                            ((WINDOW_WIDTH / 2) + (i * green_pipe_texture.width * 3)) as f32,
                            (rand::random_range(((WINDOW_HEIGHT / 2) + 20)..=(WINDOW_HEIGHT - 80)))
                                as f32,
                        ),
                    )
                })
                .collect(),
            pipes_pos_top: (0..MAX_PIPES_PER_SCENE)
                .map(|i| -> (i32, Vector2) {
                    (
                        i,
                        Vector2::new(
                            (((WINDOW_WIDTH / 2) + (i * green_pipe_texture.width * 3))
                                + green_pipe_texture.width) as f32,
                            (rand::random_range(20..=(WINDOW_HEIGHT / 2) - 20)) as f32,
                        ),
                    )
                })
                .collect(),
            initial_velocity,
            final_velocity: initial_velocity,
            bg_pos: Vector2::zero(),
            paused: false,
            game_over: false,
            score: 0,
        }
    }
}

fn main() {
    let (mut rl, thread) = raylib::init()
        .imgui_theme(ImGuiTheme::Dark)
        .title("Flappy Bird")
        .size(800, 400)
        .build();

    let red_bird_image_sequence = [
        Image::load_image("assets/flappy-bird-assets/sprites/redbird-upflap.png"),
        Image::load_image("assets/flappy-bird-assets/sprites/redbird-midflap.png"),
        Image::load_image("assets/flappy-bird-assets/sprites/redbird-downflap.png"),
    ]
    .map(|image| {
        image
            .map_err(|err| panic!("ERROR: loading image: {err}"))
            .unwrap()
    });

    let red_bird_texture_sequence = red_bird_image_sequence.map(|image| {
        rl.load_texture_from_image(&thread, &image)
            .map_err(|err| panic!("ERROR: loading texture from image: {err}"))
            .unwrap()
    });

    let green_pipe_image = Image::load_image("assets/flappy-bird-assets/sprites/pipe-green.png")
        .map_err(|err| panic!("ERROR: loading image from assets: {err}"))
        .unwrap();

    let green_pipe_texture = rl
        .load_texture_from_image(&thread, &green_pipe_image)
        .map_err(|err| panic!("ERROR: loading pipe texture: {err}"))
        .unwrap();

    let night_bg_image =
        Image::load_image("assets/flappy-bird-assets/sprites/background-night.png")
            .map_err(|err| panic!("ERROR: loading image: {err}"))
            .unwrap();

    let night_bg_texture = rl
        .load_texture_from_image(&thread, &night_bg_image)
        .map_err(|err| panic!("ERROR: loading texture: {err}"))
        .unwrap();

    let mut state = GameState::new(
        0.0,
        red_bird_texture_sequence.len(),
        &green_pipe_texture,
        &red_bird_texture_sequence[0],
    );

    struct ScoredAtPipe {
        pipe_id: i32,
        scored: bool,
    }

    let mut scored_at_pipe = ScoredAtPipe {
        pipe_id: 0,
        scored: false,
    };

    while !rl.window_should_close() {
        let mut d = rl.begin_drawing(&thread);
        d.clear_background(Color::RAYWHITE);

        if d.is_key_pressed(KeyboardKey::KEY_TAB) {
            state.paused = !state.paused;
        }
        // reset game
        if state.game_over
            && (d.is_key_pressed(KeyboardKey::KEY_P) || d.is_key_pressed(KeyboardKey::KEY_R))
        {
            state = GameState::new(
                0.0,
                red_bird_texture_sequence.len(),
                &green_pipe_texture,
                &red_bird_texture_sequence[0],
            );
        }

        if state.game_over && d.is_key_pressed(KeyboardKey::KEY_NULL) {
            state.paused = false;
        }

        let fps = d.get_fps();

        let dt = d.get_frame_time();

        state.paused = state.game_over;

        // Data update Part of the game
        if !state.paused {
            state.current_frame_timer += dt;

            state.final_velocity = state.initial_velocity.powi(2) + 2.0 * GRAVITY;

            // updating bird's position and it's rect for collision detection
            state.bird_pos_rect.y += (dt * GRAVITY);

            state.bg_pos.x += (dt * BG_POS_VELOCITY);

            // INFO:
            // here we are wrapping the rendering of our 8 pipes of texture by rendering pipes removed
            // from left and sending it back to right side of the screen
            // We kinda accomplish that by getting the last pipe in the screen and offsetting the
            // current pipe position to behind that by the given gap
            for idx in (0..MAX_PIPES_PER_SCENE as usize) {
                let last_pipe_idx = if idx == 0 { 7 } else { idx - 1 };

                let (last_top_pipe_id, last_top_pipe_pos) = state.pipes_pos_top[last_pipe_idx];
                let (top_pipe_id, top_pipe_pos) = &mut state.pipes_pos_top[idx];
                if (top_pipe_pos.x <= 0.0) {
                    top_pipe_pos.x = last_top_pipe_pos.x + (green_pipe_texture.width * 3) as f32;
                    top_pipe_pos.y = (rand::random_range(20..=(WINDOW_HEIGHT / 2) - 20)) as f32;
                } else {
                    top_pipe_pos.x -= 100.0 * dt;
                }

                let (last_bottom_pipe_id, last_bottom_pipe_pos) =
                    state.pipes_pos_bottom[last_pipe_idx];
                let (bottom_pipe_id, bottom_pipe_pos) = &mut state.pipes_pos_bottom[idx];
                if (bottom_pipe_pos.x <= -green_pipe_texture.width as f32) {
                    bottom_pipe_pos.x =
                        last_bottom_pipe_pos.x + (green_pipe_texture.width * 3) as f32;
                    bottom_pipe_pos.y =
                        (rand::random_range(((WINDOW_HEIGHT / 2) + 20)..=(WINDOW_HEIGHT - 80)))
                            as f32;
                } else {
                    bottom_pipe_pos.x -= 100.0 * dt;
                }
            }

            // detect collision

            // handle input events
            if d.is_key_down(KeyboardKey::KEY_SPACE) {
                state.bird_pos_rect.y -= (dt * 250.0);
                state.bird_angle = -25.0;
            } else {
                state.bird_angle = 10.0;
            }

            if state.current_frame_timer >= FRAME_SPEED {
                state.current_frame_index =
                    (state.current_frame_index + 1) % state.bird_sequence_len;
                state.current_frame_timer = 0.0;
            }
        }
        // rendering part of the game
        night_bg_texture.set_texture_wrap(&thread, TextureWrap::TEXTURE_WRAP_REPEAT);

        d.draw_texture_rec(
            &night_bg_texture,
            Rectangle::new(
                state.bg_pos.x,
                state.bg_pos.y,
                WINDOW_WIDTH as f32,
                WINDOW_HEIGHT as f32,
            ),
            Vector2::zero(),
            Color::WHITE,
        );

        d.draw_texture_ex(
            &red_bird_texture_sequence[state.current_frame_index],
            Vector2::new(state.bird_pos_rect.x, state.bird_pos_rect.y),
            state.bird_angle,
            1.0,
            Color::WHITE,
        );

        for idx in (0..MAX_PIPES_PER_SCENE as usize) {
            let (top_pipe_id, top_pipe_pos) = state.pipes_pos_top[idx];
            let (bottom_pipe_id, bottom_pipe_pos) = state.pipes_pos_bottom[idx];

            d.draw_texture_ex(&green_pipe_texture, bottom_pipe_pos, 0.0, 1.0, Color::WHITE);
            d.draw_texture_ex(&green_pipe_texture, top_pipe_pos, 180.0, 1.0, Color::WHITE);

            let top_pipe_pos_rect = Rectangle::new(
                top_pipe_pos.x - (green_pipe_texture.width - PLAYER_ERR_OFFSET as i32 / 2) as f32,
                0.0,
                green_pipe_texture.width as f32 - PLAYER_ERR_OFFSET,
                top_pipe_pos.y,
            );

            let bottom_pipe_pos_rect = Rectangle::new(
                bottom_pipe_pos.x + PLAYER_ERR_OFFSET / 2.0,
                bottom_pipe_pos.y,
                green_pipe_texture.width as f32 - PLAYER_ERR_OFFSET,
                WINDOW_HEIGHT as f32 - bottom_pipe_pos.y,
            );

            let crossing_pipe_collision_rect = Rectangle::new(
                top_pipe_pos_rect.x,
                top_pipe_pos_rect.y + top_pipe_pos_rect.height,
                green_pipe_texture.width as f32,
                WINDOW_HEIGHT as f32 - (bottom_pipe_pos_rect.height + top_pipe_pos_rect.height),
            );

            let (crossing_pipe_line_start, crossing_pipe_line_end) = (
                Vector2::new(
                    crossing_pipe_collision_rect.x + crossing_pipe_collision_rect.width - 10.0,
                    crossing_pipe_collision_rect.y,
                ),
                Vector2::new(
                    crossing_pipe_collision_rect.x + crossing_pipe_collision_rect.width - 10.0,
                    crossing_pipe_collision_rect.y + crossing_pipe_collision_rect.height,
                ),
            );

            let (bird_line_start, bird_line_end) = (
                Vector2::new(
                    state.bird_pos_rect.x + state.bird_pos_rect.width,
                    state.bird_pos_rect.y,
                ),
                Vector2::new(
                    state.bird_pos_rect.x + state.bird_pos_rect.width,
                    state.bird_pos_rect.y + state.bird_pos_rect.height,
                ),
            );

            if (DEBUG) {
                // Top pipe collision rect
                d.draw_rectangle_lines(
                    top_pipe_pos_rect.x as i32,
                    top_pipe_pos_rect.y as i32,
                    top_pipe_pos_rect.width as i32,
                    top_pipe_pos_rect.height as i32,
                    Color::RED,
                );

                // bottom pipe collision rect
                d.draw_rectangle_lines(
                    bottom_pipe_pos_rect.x as i32,
                    bottom_pipe_pos_rect.y as i32,
                    bottom_pipe_pos_rect.width as i32,
                    bottom_pipe_pos_rect.height as i32,
                    Color::BLUE,
                );

                d.draw_line_v(crossing_pipe_line_start, crossing_pipe_line_end, Color::RED);
                d.draw_line_v(bird_line_start, bird_line_end, Color::HOTPINK);
            }

            if state.bird_pos_rect.check_collision_recs(&top_pipe_pos_rect)
                || state
                    .bird_pos_rect
                    .check_collision_recs(&bottom_pipe_pos_rect)
            {
                state.game_over = true;
                let game_over_text = "GAME OVER";
                let game_over_font_size = 40;

                let game_over_text_size = d.measure_text(game_over_text, game_over_font_size);
                d.draw_text(
                    game_over_text,
                    (WINDOW_WIDTH / 2) - (game_over_text_size / 2),
                    (WINDOW_HEIGHT / 2) - game_over_font_size,
                    game_over_font_size,
                    Color::BLACK,
                );

                let restart_text = "Press P or R to restart Game";
                let restart_text_font_size = 20;
                let restart_text_size = d.measure_text(restart_text, restart_text_font_size);

                d.draw_text(
                    restart_text,
                    (WINDOW_WIDTH / 2) - (restart_text_font_size / 2),
                    (WINDOW_HEIGHT / 2) + restart_text_font_size,
                    restart_text_font_size,
                    Color::BLACK,
                );
            }
        }

        let fps_text = &format!("FPS: {fps}");
        let text_width = d.measure_text(fps_text, 15);
        d.draw_rectangle(8, 8, text_width + 5, 18, Color::BLACK);
        d.draw_text(fps_text, 10, 10, 15, Color::WHITE);
        // draw moving pipes
    }
}

fn check_vertical_line_to_line_collision(
    line1_start: Vector2,
    line1_end: Vector2,
    line2_start: Vector2,
    line2_end: Vector2,
) -> bool {
    line1_start.x == line2_start.x && line1_end.x == line2_end.x
}

fn check_point_vertical_line_collision(
    point: Vector2,
    line_start: Vector2,
    line_end: Vector2,
) -> bool {
    (point.x == line_start.x && point.x == line_end.x)
        && (point.y <= line_end.y && point.y >= line_start.y)
}
