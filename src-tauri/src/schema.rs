// @generated automatically by Diesel CLI.
//
// Regenerate with `diesel print-schema` after adding a migration
// (requires `cargo install diesel_cli --no-default-features --features sqlite-bundled`).

diesel::table! {
    access_bundles (id) {
        id -> Integer,
        slug -> Text,
        name -> Text,
        description -> Nullable<Text>,
        room -> Nullable<Text>,
        preconditions -> Nullable<Text>,
        setup_minutes -> Nullable<Integer>,
        created_at -> Timestamp,
        updated_at -> Timestamp,
    }
}

diesel::table! {
    attachments (id) {
        id -> Integer,
        entity_type -> Text,
        entity_id -> Integer,
        kind -> Text,
        title -> Nullable<Text>,
        relative_path -> Text,
        mime_type -> Nullable<Text>,
        byte_size -> Nullable<Integer>,
        created_at -> Timestamp,
    }
}

diesel::table! {
    consumables (id) {
        id -> Integer,
        tool_id -> Nullable<Integer>,
        name -> Text,
        spec -> Nullable<Text>,
        quantity_on_hand -> Integer,
        unit -> Text,
        reorder_threshold -> Nullable<Integer>,
        storage_location -> Nullable<Text>,
        notes -> Nullable<Text>,
        created_at -> Timestamp,
        updated_at -> Timestamp,
    }
}

diesel::table! {
    materials (id) {
        id -> Integer,
        task_id -> Nullable<Integer>,
        project_id -> Nullable<Integer>,
        name -> Text,
        spec -> Nullable<Text>,
        quantity -> Double,
        unit -> Text,
        unit_cost_cents -> Nullable<Integer>,
        vendor -> Nullable<Text>,
        sku -> Nullable<Text>,
        url -> Nullable<Text>,
        on_hand -> Bool,
        notes -> Nullable<Text>,
        position -> Integer,
        created_at -> Timestamp,
        updated_at -> Timestamp,
    }
}

diesel::table! {
    notes (id) {
        id -> Integer,
        entity_type -> Text,
        entity_id -> Integer,
        title -> Text,
        body_markdown -> Text,
        created_at -> Timestamp,
        updated_at -> Timestamp,
    }
}

diesel::table! {
    parts (id) {
        id -> Integer,
        task_id -> Nullable<Integer>,
        project_id -> Nullable<Integer>,
        name -> Text,
        part_number -> Nullable<Text>,
        vendor -> Nullable<Text>,
        url -> Nullable<Text>,
        quantity -> Integer,
        cost_cents -> Nullable<Integer>,
        status -> Text,
        ordered_on -> Nullable<Date>,
        notes -> Nullable<Text>,
        created_at -> Timestamp,
        updated_at -> Timestamp,
    }
}

diesel::table! {
    projects (id) {
        id -> Integer,
        name -> Text,
        room -> Nullable<Text>,
        description -> Nullable<Text>,
        status -> Text,
        priority -> Integer,
        season -> Nullable<Text>,
        due_date -> Nullable<Date>,
        budget_cents -> Nullable<Integer>,
        created_at -> Timestamp,
        updated_at -> Timestamp,
    }
}

diesel::table! {
    recurrences (id) {
        id -> Integer,
        task_id -> Integer,
        interval_unit -> Text,
        interval_count -> Integer,
        anchor_to_completion -> Bool,
        last_completed_on -> Nullable<Date>,
        next_due_on -> Nullable<Date>,
        active -> Bool,
        created_at -> Timestamp,
        updated_at -> Timestamp,
    }
}

diesel::table! {
    steps (id) {
        id -> Integer,
        task_id -> Integer,
        position -> Integer,
        instruction -> Text,
        minutes -> Nullable<Integer>,
        skill_level -> Nullable<Integer>,
        warning -> Nullable<Text>,
        created_at -> Timestamp,
        updated_at -> Timestamp,
    }
}

diesel::table! {
    task_bundles (task_id, bundle_id) {
        task_id -> Integer,
        bundle_id -> Integer,
    }
}

diesel::table! {
    task_tools (task_id, tool_id) {
        task_id -> Integer,
        tool_id -> Integer,
    }
}

diesel::table! {
    tasks (id) {
        id -> Integer,
        project_id -> Nullable<Integer>,
        parent_task_id -> Nullable<Integer>,
        title -> Text,
        notes -> Nullable<Text>,
        room -> Nullable<Text>,
        status -> Text,
        priority -> Integer,
        season -> Nullable<Text>,
        due_date -> Nullable<Date>,
        estimated_cost_cents -> Nullable<Integer>,
        actual_cost_cents -> Nullable<Integer>,
        position -> Integer,
        completed_at -> Nullable<Timestamp>,
        created_at -> Timestamp,
        updated_at -> Timestamp,
        skill_level -> Nullable<Integer>,
        impact -> Nullable<Integer>,
        diy_minutes -> Nullable<Integer>,
        diy_cost_cents -> Nullable<Integer>,
        contractor_cost_low_cents -> Nullable<Integer>,
        contractor_cost_high_cents -> Nullable<Integer>,
        permit_required -> Bool,
    }
}

diesel::table! {
    tools (id) {
        id -> Integer,
        name -> Text,
        brand -> Nullable<Text>,
        model_number -> Nullable<Text>,
        serial_number -> Nullable<Text>,
        category -> Nullable<Text>,
        platform -> Nullable<Text>,
        storage_location -> Nullable<Text>,
        purchase_date -> Nullable<Date>,
        purchase_price_cents -> Nullable<Integer>,
        quantity -> Integer,
        notes -> Nullable<Text>,
        created_at -> Timestamp,
        updated_at -> Timestamp,
    }
}

diesel::joinable!(consumables -> tools (tool_id));
diesel::joinable!(materials -> projects (project_id));
diesel::joinable!(materials -> tasks (task_id));
diesel::joinable!(parts -> projects (project_id));
diesel::joinable!(parts -> tasks (task_id));
diesel::joinable!(recurrences -> tasks (task_id));
diesel::joinable!(steps -> tasks (task_id));
diesel::joinable!(task_bundles -> access_bundles (bundle_id));
diesel::joinable!(task_bundles -> tasks (task_id));
diesel::joinable!(task_tools -> tasks (task_id));
diesel::joinable!(task_tools -> tools (tool_id));
diesel::joinable!(tasks -> projects (project_id));

diesel::allow_tables_to_appear_in_same_query!(
    access_bundles,
    attachments,
    consumables,
    materials,
    notes,
    parts,
    projects,
    recurrences,
    steps,
    task_bundles,
    task_tools,
    tasks,
    tools,
);
