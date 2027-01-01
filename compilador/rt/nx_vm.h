/* ---- Llamar a lo de fuera por su número, para el intérprete escrito en Nexo ----
   Lo usa std/raw.n. Los programas que no lo piden no llevan nada de esto. */
#ifdef NX_USE_spot_find
#define nx_vm_bytes(to,x) do{__typeof__(x) r_=x;memcpy(to,&r_,sizeof r_);}while(0)
#include <setjmp.h>
typedef struct{void* p;nx_i64 n,c;} nx_vm_list;
static int64_t nx_spot_part(int64_t);
static int64_t nx_spot_spent(int64_t);
static int64_t nx_spot_mark(const nx_str*,int64_t);
static int64_t nx_spot_host(void);
static int64_t nx_spot_held(int64_t);
static bool nx_spot_place(const nx_str*,const nx_str*);
static bool nx_spot_enter(const nx_str*);
static void nx_spot_nap(int64_t);
static nx_str nx_spot_carried(const nx_str*);
/* De `std/`: lo escribe `nexo interno externas` */
static void nx_vm_app_detail(void* to,int64_t* a){(void)to;(void)a;*(nx_str*)to=nx_app_detail();}
static void nx_vm_app_exit(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_app_exit(*(void**)(a+0),*(int64_t*)(a+1),*(bool*)(a+2));}
static void nx_vm_app_exit_status(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_app_exit_status(*(int64_t*)(a+0));}
static void nx_vm_app_exit_text(void* to,int64_t* a){(void)to;(void)a;*(nx_str*)to=nx_app_exit_text(*(int64_t*)(a+0));}
static void nx_vm_app_interrupt(void* to,int64_t* a){(void)to;(void)a;*(bool*)to=nx_app_interrupt(*(int64_t*)(a+0));}
static void nx_vm_app_last(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_app_last();}
static void nx_vm_app_note(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_app_note(*(void**)(a+0),*(int64_t*)(a+1));}
static void nx_vm_arena_tag(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_arena_tag();}
static void nx_vm_bytes_append(void* to,int64_t* a){(void)to;(void)a;nx_bytes_append(*(void**)(a+0),*(void**)(a+1),*(int64_t*)(a+2),*(int64_t*)(a+3));}
static void nx_vm_cli_arg(void* to,int64_t* a){(void)to;(void)a;*(bool*)to=nx_cli_arg(*(int64_t*)(a+0),*(void**)(a+1));}
static void nx_vm_console_fill(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_console_fill(*(int64_t*)(a+0));}
static void nx_vm_console_find(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_console_find(*(int64_t*)(a+0),*(int64_t*)(a+1),*(void**)(a+2),*(void**)(a+3));}
static void nx_vm_console_flush(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_console_flush();}
static void nx_vm_console_take(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_console_take(*(void**)(a+0),*(int64_t*)(a+1),*(int64_t*)(a+2),*(int64_t*)(a+3));}
static void nx_vm_console_take_bytes(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_console_take_bytes(*(void**)(a+0),*(int64_t*)(a+1));}
static void nx_vm_console_terminal(void* to,int64_t* a){(void)to;(void)a;*(bool*)to=nx_console_terminal(*(int64_t*)(a+0));}
static void nx_vm_console_write(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_console_write(*(void**)(a+0),*(bool*)(a+1));}
static void nx_vm_console_write_bytes(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_console_write_bytes(**(nx_part**)(a+0));}
static void nx_vm_console_write_error(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_console_write_error(*(void**)(a+0));}
static void nx_vm_dir_next(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_dir_next(*(void**)(a+0),*(void**)(a+1));}
static void nx_vm_dir_open(void* to,int64_t* a){(void)to;(void)a;__typeof__(nx_dir_open(*(void**)(a+0),*(void**)(a+1))) r=nx_dir_open(*(void**)(a+0),*(void**)(a+1));memcpy(to,&r,sizeof r);}
static void nx_vm_env_folder(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_env_folder(*(void**)(a+0));}
static void nx_vm_env_get(void* to,int64_t* a){(void)to;(void)a;*(bool*)to=nx_env_get(*(void**)(a+0),*(void**)(a+1));}
static void nx_vm_env_program(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_env_program(*(void**)(a+0));}
static void nx_vm_f32_bits(void* to,int64_t* a){(void)to;(void)a;*(uint32_t*)to=nx_f32_bits(*(float*)(a+0));}
static void nx_vm_f32_of_bits(void* to,int64_t* a){(void)to;(void)a;*(float*)to=nx_f32_of_bits(*(uint32_t*)(a+0));}
static void nx_vm_f64_bits(void* to,int64_t* a){(void)to;(void)a;*(uint64_t*)to=nx_f64_bits(*(double*)(a+0));}
static void nx_vm_f64_of_bits(void* to,int64_t* a){(void)to;(void)a;*(double*)to=nx_f64_of_bits(*(uint64_t*)(a+0));}
static void nx_vm_file_finish(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_file_finish(*(void**)(a+0));}
static void nx_vm_file_open(void* to,int64_t* a){(void)to;(void)a;__typeof__(nx_file_open(*(void**)(a+0),*(int64_t*)(a+1),*(void**)(a+2))) r=nx_file_open(*(void**)(a+0),*(int64_t*)(a+1),*(void**)(a+2));memcpy(to,&r,sizeof r);}
static void nx_vm_file_read(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_file_read(*(void**)(a+0),*(int64_t*)(a+1),*(void**)(a+2));}
static void nx_vm_file_write(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_file_write(*(void**)(a+0),**(nx_part**)(a+1));}
static void nx_vm_file_write_text(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_file_write_text(*(void**)(a+0),*(void**)(a+1),*(int64_t*)(a+2));}
static void nx_vm_float_unsign(void* to,int64_t* a){(void)to;(void)a;nx_float_unsign(*(void**)(a+0));}
static void nx_vm_fs_kind(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_fs_kind(*(void**)(a+0),*(void**)(a+1));}
static void nx_vm_fs_lock(void* to,int64_t* a){(void)to;(void)a;*(bool*)to=nx_fs_lock(*(void**)(a+0),*(bool*)(a+1));}
static void nx_vm_fs_make_dir(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_fs_make_dir(*(void**)(a+0));}
static void nx_vm_fs_move(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_fs_move(*(void**)(a+0),*(void**)(a+1));}
static void nx_vm_fs_real(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_fs_real(*(void**)(a+0),*(void**)(a+1));}
static void nx_vm_fs_remove(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_fs_remove(*(void**)(a+0));}
static void nx_vm_fs_remove_dir(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_fs_remove_dir(*(void**)(a+0));}
static void nx_vm_fs_rights(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_fs_rights(*(void**)(a+0),*(void**)(a+1));}
static void nx_vm_fs_time(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_fs_time(*(void**)(a+0),*(void**)(a+1));}
static void nx_vm_hash_veils(void* to,int64_t* a){(void)to;(void)a;*(bool*)to=nx_hash_veils();}
static void nx_vm_math_sqrt(void* to,int64_t* a){(void)to;(void)a;*(double*)to=nx_math_sqrt(*(double*)(a+0));}
static void nx_vm_mock_env(void* to,int64_t* a){(void)to;(void)a;*(nx_str*)to=nx_mock_env();}
static void nx_vm_mock_id(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_mock_id(*(void**)(a+0));}
static void nx_vm_mock_log(void* to,int64_t* a){(void)to;(void)a;nx_mock_log(*(void**)(a+0));}
static void nx_vm_mock_next(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_mock_next(*(int64_t*)(a+0));}
static void nx_vm_mock_print(void* to,int64_t* a){(void)to;(void)a;nx_mock_print(*(int64_t*)(a+0));}
static void nx_vm_net_accept(void* to,int64_t* a){(void)to;(void)a;__typeof__(nx_net_accept(*(void**)(a+0),*(void**)(a+1),*(void**)(a+2))) r=nx_net_accept(*(void**)(a+0),*(void**)(a+1),*(void**)(a+2));memcpy(to,&r,sizeof r);}
static void nx_vm_net_agree(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_net_agree(*(void**)(a+0));}
static void nx_vm_net_any(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_net_any(*(void**)(a+0),*(int64_t*)(a+1));}
static void nx_vm_net_find(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_net_find(*(void**)(a+0),*(void**)(a+1));}
static void nx_vm_net_handle(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_net_handle(*(void**)(a+0));}
static void nx_vm_net_identity(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_net_identity(*(void**)(a+0),*(void**)(a+1),*(void**)(a+2));}
static void nx_vm_net_listen(void* to,int64_t* a){(void)to;(void)a;__typeof__(nx_net_listen(*(void**)(a+0),*(int64_t*)(a+1),*(void**)(a+2))) r=nx_net_listen(*(void**)(a+0),*(int64_t*)(a+1),*(void**)(a+2));memcpy(to,&r,sizeof r);}
static void nx_vm_net_open(void* to,int64_t* a){(void)to;(void)a;__typeof__(nx_net_open(*(void**)(a+0),*(int64_t*)(a+1),*(int64_t*)(a+2),*(void**)(a+3))) r=nx_net_open(*(void**)(a+0),*(int64_t*)(a+1),*(int64_t*)(a+2),*(void**)(a+3));memcpy(to,&r,sizeof r);}
static void nx_vm_net_opened(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_net_opened(*(void**)(a+0));}
static void nx_vm_net_port(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_net_port(*(void**)(a+0));}
static void nx_vm_net_receive(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_net_receive(*(void**)(a+0),*(int64_t*)(a+1),*(void**)(a+2));}
static void nx_vm_net_secure(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_net_secure(*(void**)(a+0),*(void**)(a+1),*(void**)(a+2),*(bool*)(a+3));}
static void nx_vm_net_send(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_net_send(*(void**)(a+0),**(nx_part**)(a+1));}
static void nx_vm_net_send_text(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_net_send_text(*(void**)(a+0),*(void**)(a+1),*(int64_t*)(a+2));}
static void nx_vm_net_shut_write(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_net_shut_write(*(void**)(a+0));}
static void nx_vm_net_wait(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_net_wait(*(void**)(a+0),*(bool*)(a+1),*(int64_t*)(a+2));}
static void nx_vm_net_watch(void* to,int64_t* a){(void)to;(void)a;nx_net_watch(*(void**)(a+0),*(bool*)(a+1),*(int64_t*)(a+2));}
static void nx_vm_process_id(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_process_id(*(void**)(a+0));}
static void nx_vm_process_own(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_process_own();}
static void nx_vm_process_read(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_process_read(*(void**)(a+0),*(int64_t*)(a+1),*(void**)(a+2));}
static void nx_vm_process_start(void* to,int64_t* a){(void)to;(void)a;__typeof__(nx_process_start(*(void**)(a+0),*(void**)(a+1),*(void**)(a+2),*(int64_t*)(a+3),*(void**)(a+4))) r=nx_process_start(*(void**)(a+0),*(void**)(a+1),*(void**)(a+2),*(int64_t*)(a+3),*(void**)(a+4));memcpy(to,&r,sizeof r);}
static void nx_vm_process_stop(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_process_stop(*(void**)(a+0));}
static void nx_vm_process_wait(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_process_wait(*(void**)(a+0),*(int64_t*)(a+1),*(void**)(a+2));}
static void nx_vm_process_write(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_process_write(*(void**)(a+0),**(nx_part**)(a+1),*(bool*)(a+2));}
static void nx_vm_spot_carried(void* to,int64_t* a){(void)to;(void)a;*(nx_str*)to=nx_spot_carried(*(void**)(a+0));}
static void nx_vm_spot_enter(void* to,int64_t* a){(void)to;(void)a;*(bool*)to=nx_spot_enter(*(void**)(a+0));}
static void nx_vm_spot_held(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_spot_held(*(int64_t*)(a+0));}
static void nx_vm_spot_host(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_spot_host();}
static void nx_vm_spot_mark(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_spot_mark(*(void**)(a+0),*(int64_t*)(a+1));}
static void nx_vm_spot_nap(void* to,int64_t* a){(void)to;(void)a;nx_spot_nap(*(int64_t*)(a+0));}
static void nx_vm_spot_part(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_spot_part(*(int64_t*)(a+0));}
static void nx_vm_spot_place(void* to,int64_t* a){(void)to;(void)a;*(bool*)to=nx_spot_place(*(void**)(a+0),*(void**)(a+1));}
static void nx_vm_spot_spent(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_spot_spent(*(int64_t*)(a+0));}
static void nx_vm_system_windows(void* to,int64_t* a){(void)to;(void)a;*(bool*)to=nx_system_windows();}
static void nx_vm_task_alarm(void* to,int64_t* a){(void)to;(void)a;nx_task_alarm(*(int64_t*)(a+0));}
static void nx_vm_task_clock(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_task_clock();}
static void nx_vm_task_close(void* to,int64_t* a){(void)to;(void)a;nx_task_close();}
static void nx_vm_task_current(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_task_current();}
static void nx_vm_task_end(void* to,int64_t* a){(void)to;(void)a;nx_task_end(*(int64_t*)(a+0),*(int64_t*)(a+1));}
static void nx_vm_task_enter(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_task_enter(*(int64_t*)(a+0));}
static void nx_vm_task_free(void* to,int64_t* a){(void)to;(void)a;nx_task_free(*(int64_t*)(a+0));}
static void nx_vm_task_new(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_task_new();}
static void nx_vm_task_next(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_task_next();}
static void nx_vm_task_open(void* to,int64_t* a){(void)to;(void)a;nx_task_open();}
static void nx_vm_task_send(void* to,int64_t* a){(void)to;(void)a;nx_task_send(*(int64_t*)(a+0));}
static void nx_vm_task_settle(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_task_settle(*(int64_t*)(a+0));}
static void nx_vm_task_short(void* to,int64_t* a){(void)to;(void)a;*(bool*)to=nx_task_short();}
static void nx_vm_task_state(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_task_state(*(int64_t*)(a+0));}
static void nx_vm_task_stop(void* to,int64_t* a){(void)to;(void)a;nx_task_stop(*(int64_t*)(a+0));}
static void nx_vm_task_stopped(void* to,int64_t* a){(void)to;(void)a;*(bool*)to=nx_task_stopped(*(int64_t*)(a+0));}
static void nx_vm_task_wake(void* to,int64_t* a){(void)to;(void)a;nx_task_wake(*(int64_t*)(a+0));}
static void nx_vm_task_watch(void* to,int64_t* a){(void)to;(void)a;nx_task_watch(*(int64_t*)(a+0));}
static void nx_vm_test_dir(void* to,int64_t* a){(void)to;(void)a;*(nx_str*)to=nx_test_dir();}
static void nx_vm_text_add_bytes(void* to,int64_t* a){(void)to;(void)a;*(bool*)to=nx_text_add_bytes(*(void**)(a+0),**(nx_part**)(a+1));}
static void nx_vm_text_alive(void* to,int64_t* a){(void)to;(void)a;*(bool*)to=nx_text_alive(*(int64_t*)(a+0));}
static void nx_vm_text_append(void* to,int64_t* a){(void)to;(void)a;nx_text_append(*(void**)(a+0),*(void**)(a+1));}
static void nx_vm_text_byte_at(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_text_byte_at(*(void**)(a+0),*(int64_t*)(a+1));}
static void nx_vm_text_byte_len(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_text_byte_len(*(void**)(a+0));}
static void nx_vm_text_find_byte(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_text_find_byte(*(void**)(a+0),*(int64_t*)(a+1),*(int64_t*)(a+2),*(int64_t*)(a+3));}
static void nx_vm_text_held(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_text_held(*(void**)(a+0));}
static void nx_vm_text_is_utf8(void* to,int64_t* a){(void)to;(void)a;*(bool*)to=nx_text_is_utf8(**(nx_part**)(a+0));}
static void nx_vm_text_origin(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_text_origin(*(void**)(a+0));}
static void nx_vm_text_room(void* to,int64_t* a){(void)to;(void)a;nx_text_room(*(void**)(a+0),*(int64_t*)(a+1));}
static void nx_vm_text_slice(void* to,int64_t* a){(void)to;(void)a;*(nx_str*)to=nx_text_slice(*(void**)(a+0),*(int64_t*)(a+1),*(int64_t*)(a+2));}
static void nx_vm_text_to_bytes(void* to,int64_t* a){(void)to;(void)a;__typeof__(nx_text_to_bytes(*(void**)(a+0))) r=nx_text_to_bytes(*(void**)(a+0));memcpy(to,&r,sizeof r);}
static void nx_vm_text_word_at(void* to,int64_t* a){(void)to;(void)a;*(uint64_t*)to=nx_text_word_at(*(void**)(a+0),*(int64_t*)(a+1));}
static void nx_vm_time_cpu_ticks(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_time_cpu_ticks();}
static void nx_vm_time_ticks(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_time_ticks();}
static void nx_vm_time_unix_millis(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_time_unix_millis();}
static void nx_vm_u64_high(void* to,int64_t* a){(void)to;(void)a;*(uint64_t*)to=nx_u64_high(*(uint64_t*)(a+0),*(uint64_t*)(a+1));}
static void nx_vm_u64_leading(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_u64_leading(*(uint64_t*)(a+0));}
static void nx_vm_u64_trailing(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_u64_trailing(*(uint64_t*)(a+0));}
/* Hasta aquí */
/* Lo que en un ejecutable no es una función de fuera, sino una instrucción. `a[0]` es dónde, y en los bloques de `std.mem`, `a[1]`, lo que ocupa cada uno. */
static void nx_vm_mock_open(void* to,int64_t* a){(void)to;(void)a;*(nx_res*)to=nx_mock_open(a[0]);}
static void nx_vm_mock_blocking_open(void* to,int64_t* a){(void)to;(void)a;*(nx_res*)to=nx_mock_blocking_open(a[0]);}
static void nx_vm_task_stopping(void* to,int64_t* a){(void)to;(void)a;*(bool*)to=nx_task_stopping();}
static void nx_vm_mock_inspect(void* to,int64_t* a){(void)to;(void)a;nx_mock_inspect((nx_res*)(intptr_t)a[0]);}
static void nx_vm_task_keep(void* to,int64_t* a){(void)to;(void)a;nx_task_keep(a[0],(nx_future*)(intptr_t)a[1]);}
static void nx_vm_task_fetch(void* to,int64_t* a){(void)to;(void)a;*(nx_future**)to=nx_task_fetch(a[0]);}
static void nx_vm_raw_reserve(void* to,int64_t* a){(void)to;(void)a;nx_vm_list* l=(nx_vm_list*)(void*)(intptr_t)a[0];*(bool*)to=nx_blocks_open(a[0],a[1],a[2],a[3]);}
static void nx_vm_raw_resize(void* to,int64_t* a){(void)to;(void)a;nx_vm_list* l=(nx_vm_list*)(void*)(intptr_t)a[0];*(bool*)to=nx_blocks_resize(0,a[0],a[1],a[2]);}
static void nx_vm_raw_lanes(void* to,int64_t* a){
 int64_t op=a[0]&255,n=a[0]>>8,k=a[1]&15,i;unsigned char r[16],x[16],y[16];const unsigned char*p=(const unsigned char*)(intptr_t)a[2],*q=(const unsigned char*)(intptr_t)a[3];
 if(op==13){const nx_block*s=(const nx_block*)p,*t=(const nx_block*)q;*(bool*)to=(char*)s->p+s->n*k<=(char*)t->p||(char*)t->p+t->n*k<=(char*)s->p;return;}
 if(op==16){const nx_block*s=(const nx_block*)p;*(int64_t*)to=(nx_u64)a[3]<(nx_u64)s->n?((const unsigned char*)s->p)[a[3]]:-1;return;}
 if(op==17){const nx_str*s=(const nx_str*)p;nx_block b;b.p=(void*)nx_str_p(s);b.n=nx_str_n(s);memcpy(to,&b,16);return;}
 if(op==18){int64_t c;memcpy(&c,q,8);memcpy(y,(const void*)(intptr_t)a[4],16);for(i=0;i<c&&(p[i]==y[0])!=(n!=0);i++){}memcpy(to,&i,8);return;}
 if(op==0){memcpy(to,p,16);return;}
 if(op==1){memcpy((void*)(intptr_t)a[2],q,16);return;}
 if(op==14){memset(r,0,16);for(i=0;i<16/k;i++)memcpy(r+i*k,p+i*n,(size_t)n);memcpy(to,r,16);return;}
 if(op==2){for(i=0;i<16;i+=k)memcpy(r+i,p,(size_t)k);memcpy(to,r,16);return;}
 if(op==15){double u,v;memcpy(&u,p,8);memcpy(&v,p+8,8);u+=v;memcpy(to,&u,8);return;}
 if(op==19){if(k==8){double u,v;memcpy(&u,q,8);for(i=0;i<16;i+=8){memcpy(&v,p+i,8);u+=v;}memcpy(to,&u,8);}else{float u,v;memcpy(&u,q,4);for(i=0;i<16;i+=4){memcpy(&v,p+i,4);u+=v;}memcpy(to,&u,4);}return;}
 memcpy(x,p,16);if(op!=10&&op!=11)memcpy(y,q,16);
 if(op==12){for(i=0;i<16&&!(x[i]&y[i]);i++){}*(bool*)to=i==16;return;}
 for(i=0;i<16;i+=k){
  if(a[1]>=16&&op<=6){
   if(k==8){double u,v;memcpy(&u,x+i,8);memcpy(&v,y+i,8);u=op==3?u+v:op==4?u-v:op==5?u*v:u/v;memcpy(r+i,&u,8);}
   else{float u,v;memcpy(&u,x+i,4);memcpy(&v,y+i,4);u=op==3?u+v:op==4?u-v:op==5?u*v:u/v;memcpy(r+i,&u,4);}
  }else{
   uint64_t u=0,v=0;memcpy(&u,x+i,(size_t)k);if(op!=10&&op!=11)memcpy(&v,y+i,(size_t)k);
   u=op==3?u+v:op==4?u-v:op==5?u*v:op==7?u&v:op==8?u|v:op==9?u^v:op==10?u<<n:u>>n;memcpy(r+i,&u,(size_t)k);
  }
 }
 memcpy(to,r,16);
}
static void nx_vm_raw_fill(void* to,int64_t* a){(void)to;memset((void*)(intptr_t)a[0],(int)(a[2]&255),(size_t)a[3]);}
static void nx_vm_raw_zeros(void* to,int64_t* a){(void)to;(void)a;*(bool*)to=nx_lists_zeros(a[0],a[1],a[2]);}
static void nx_vm_raw_tryroom(void* to,int64_t* a){(void)to;(void)a;nx_vm_list* l=(nx_vm_list*)(void*)(intptr_t)a[0];*(bool*)to=a[2]<=l->c-l->n||nx_lists_try(a[0],a[1],a[2]);}
static void nx_vm_raw_release(void* to,int64_t* a){(void)to;(void)a;nx_vm_list* l=(nx_vm_list*)(void*)(intptr_t)a[0];nx_blocks_release(0,NX_ADDR(l->p),l->n);l->p=0;l->n=l->c=0;}
static void nx_vm_raw_capacity(void* to,int64_t* a){(void)to;(void)a;nx_vm_list* l=(nx_vm_list*)(void*)(intptr_t)a[0];*(int64_t*)to=l->c;}
static void nx_vm_raw_live(void* to,int64_t* a){(void)to;(void)a;nx_vm_list* l=(nx_vm_list*)(void*)(intptr_t)a[0];*(bool*)to=(nx_u64)a[2]<(nx_u64)l->n||nx_blocks_loose(NX_ADDR(l->p),l->c,a[2]);}
static void nx_vm_raw_filled(void* to,int64_t* a){(void)to;(void)a;nx_vm_list* l=(nx_vm_list*)(void*)(intptr_t)a[0];*(int64_t*)to=l->n;}
static void nx_vm_raw_init(void* to,int64_t* a){(void)to;(void)a;nx_vm_list* l=(nx_vm_list*)(void*)(intptr_t)a[0];if(a[2]!=l->n||a[2]>=l->c||NX_RAW(l->p)->loose)nx_blocks_put(0,a[0],a[1],a[2]);else l->n++;memcpy((char*)l->p+a[2]*a[1],(void*)(intptr_t)a[3],(size_t)a[1]);}
static void nx_vm_raw_take(void* to,int64_t* a){(void)to;(void)a;nx_vm_list* l=(nx_vm_list*)(void*)(intptr_t)a[0];if(a[2]!=l->n-1||a[2]<0||NX_RAW(l->p)->loose)nx_blocks_out(0,a[0],a[1],a[2]);else l->n--;memcpy(to,(char*)l->p+a[2]*a[1],(size_t)a[1]);}
static void nx_vm_raw_span(void* to,int64_t* a){(void)to;(void)a;nx_vm_list* l=(nx_vm_list*)(void*)(intptr_t)a[0];if(a[2]<0||a[3]<a[2]||a[3]>l->n)nx_blocks_span(0,a[0],a[2],a[3]);}
static void nx_vm_raw_spot(void* to,int64_t* a){(void)to;(void)a;nx_vm_list* l=(nx_vm_list*)(void*)(intptr_t)a[0];if((nx_u64)a[2]>=(nx_u64)l->n&&!nx_blocks_loose(NX_ADDR(l->p),l->c,a[2]))nx_blocks_missing(0,a[2],l->c);*(int64_t*)to=(int64_t)(intptr_t)((char*)l->p+a[2]*a[1]);}
static void nx_vm_raw_source(void* to,int64_t* a){(void)to;(void)a;nx_vm_list* l=(nx_vm_list*)(void*)(intptr_t)a[0];*(int64_t*)to=l->p?NX_RAW(l->p)->source:0;}
static void nx_vm_raw_mark(void* to,int64_t* a){(void)to;(void)a;nx_vm_list* l=(nx_vm_list*)(void*)(intptr_t)a[0];if(l->p)NX_RAW(l->p)->source=a[2];}
static void nx_vm_raw_disown(void* to,int64_t* a){(void)to;(void)a;nx_vm_list* l=(nx_vm_list*)(void*)(intptr_t)a[0];*(int64_t*)to=nx_blocks_disown(a[0]);l->p=0;l->n=l->c=0;}
static void nx_vm_raw_age(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_blocks_age(a[2]);}
static void nx_vm_raw_adopt(void* to,int64_t* a){(void)to;(void)a;nx_vm_list* l=(nx_vm_list*)(void*)(intptr_t)a[0];(void)l;nx_blocks_adopt(0,a[0],a[2],a[3]);}
static void nx_vm_raw_look(void* to,int64_t* a){(void)to;(void)a;nx_vm_list* l=(nx_vm_list*)(void*)(intptr_t)a[0];(void)l;nx_blocks_lend(0,a[0],a[2],a[3],0);}
static void nx_vm_raw_open(void* to,int64_t* a){(void)to;(void)a;nx_vm_list* l=(nx_vm_list*)(void*)(intptr_t)a[0];(void)l;nx_blocks_lend(0,a[0],a[2],a[3],1);}
static void nx_vm_raw_looked(void* to,int64_t* a){(void)to;(void)a;nx_vm_list* l=(nx_vm_list*)(void*)(intptr_t)a[0];nx_blocks_return(a[0],a[2],0);l->p=0;l->n=l->c=0;}
static void nx_vm_raw_opened(void* to,int64_t* a){(void)to;(void)a;nx_vm_list* l=(nx_vm_list*)(void*)(intptr_t)a[0];nx_blocks_return(a[0],a[2],1);l->p=0;l->n=l->c=0;}
static void nx_vm_raw_fence(void* to,int64_t* a){(void)to;(void)a;NX_FENCE();}
static void nx_vm_raw_load_I32(void* to,int64_t* a){(void)to;(void)a;int32_t* x=(int32_t*)(intptr_t)a[0];*(int32_t*)to=nx_atom_load_I32(x);}
static void nx_vm_raw_store_I32(void* to,int64_t* a){(void)to;(void)a;int32_t* x=(int32_t*)(intptr_t)a[0];nx_atom_store_I32(x,*(int32_t*)(a+2));}
static void nx_vm_raw_cas_I32(void* to,int64_t* a){(void)to;(void)a;int32_t* x=(int32_t*)(intptr_t)a[0];*(int32_t*)to=nx_atom_cas_I32(x,*(int32_t*)(a+2),*(int32_t*)(a+3));}
static void nx_vm_raw_add_I32(void* to,int64_t* a){(void)to;(void)a;int32_t* x=(int32_t*)(intptr_t)a[0];int32_t was;if(nx_atom_add_I32(x,*(int32_t*)(a+2),&was))nx_fail(0,"desbordamiento al sumar");*(int32_t*)to=was;}
static void nx_vm_raw_sub_I32(void* to,int64_t* a){(void)to;(void)a;int32_t* x=(int32_t*)(intptr_t)a[0];int32_t was;if(nx_atom_sub_I32(x,*(int32_t*)(a+2),&was))nx_fail(0,"desbordamiento al restar");*(int32_t*)to=was;}
static void nx_vm_raw_load_I64(void* to,int64_t* a){(void)to;(void)a;int64_t* x=(int64_t*)(intptr_t)a[0];*(int64_t*)to=nx_atom_load_I64(x);}
static void nx_vm_raw_store_I64(void* to,int64_t* a){(void)to;(void)a;int64_t* x=(int64_t*)(intptr_t)a[0];nx_atom_store_I64(x,*(int64_t*)(a+2));}
static void nx_vm_raw_cas_I64(void* to,int64_t* a){(void)to;(void)a;int64_t* x=(int64_t*)(intptr_t)a[0];*(int64_t*)to=nx_atom_cas_I64(x,*(int64_t*)(a+2),*(int64_t*)(a+3));}
static void nx_vm_raw_add_I64(void* to,int64_t* a){(void)to;(void)a;int64_t* x=(int64_t*)(intptr_t)a[0];int64_t was;if(nx_atom_add_I64(x,*(int64_t*)(a+2),&was))nx_fail(0,"desbordamiento al sumar");*(int64_t*)to=was;}
static void nx_vm_raw_sub_I64(void* to,int64_t* a){(void)to;(void)a;int64_t* x=(int64_t*)(intptr_t)a[0];int64_t was;if(nx_atom_sub_I64(x,*(int64_t*)(a+2),&was))nx_fail(0,"desbordamiento al restar");*(int64_t*)to=was;}
static void nx_vm_raw_load_U32(void* to,int64_t* a){(void)to;(void)a;uint32_t* x=(uint32_t*)(intptr_t)a[0];*(uint32_t*)to=nx_atom_load_U32(x);}
static void nx_vm_raw_store_U32(void* to,int64_t* a){(void)to;(void)a;uint32_t* x=(uint32_t*)(intptr_t)a[0];nx_atom_store_U32(x,*(uint32_t*)(a+2));}
static void nx_vm_raw_cas_U32(void* to,int64_t* a){(void)to;(void)a;uint32_t* x=(uint32_t*)(intptr_t)a[0];*(uint32_t*)to=nx_atom_cas_U32(x,*(uint32_t*)(a+2),*(uint32_t*)(a+3));}
static void nx_vm_raw_add_U32(void* to,int64_t* a){(void)to;(void)a;uint32_t* x=(uint32_t*)(intptr_t)a[0];uint32_t was;if(nx_atom_add_U32(x,*(uint32_t*)(a+2),&was))nx_fail(0,"desbordamiento al sumar");*(uint32_t*)to=was;}
static void nx_vm_raw_sub_U32(void* to,int64_t* a){(void)to;(void)a;uint32_t* x=(uint32_t*)(intptr_t)a[0];uint32_t was;if(nx_atom_sub_U32(x,*(uint32_t*)(a+2),&was))nx_fail(0,"desbordamiento al restar");*(uint32_t*)to=was;}
static void nx_vm_raw_load_U64(void* to,int64_t* a){(void)to;(void)a;uint64_t* x=(uint64_t*)(intptr_t)a[0];*(uint64_t*)to=nx_atom_load_U64(x);}
static void nx_vm_raw_store_U64(void* to,int64_t* a){(void)to;(void)a;uint64_t* x=(uint64_t*)(intptr_t)a[0];nx_atom_store_U64(x,*(uint64_t*)(a+2));}
static void nx_vm_raw_cas_U64(void* to,int64_t* a){(void)to;(void)a;uint64_t* x=(uint64_t*)(intptr_t)a[0];*(uint64_t*)to=nx_atom_cas_U64(x,*(uint64_t*)(a+2),*(uint64_t*)(a+3));}
static void nx_vm_raw_add_U64(void* to,int64_t* a){(void)to;(void)a;uint64_t* x=(uint64_t*)(intptr_t)a[0];uint64_t was;if(nx_atom_add_U64(x,*(uint64_t*)(a+2),&was))nx_fail(0,"desbordamiento al sumar");*(uint64_t*)to=was;}
static void nx_vm_raw_sub_U64(void* to,int64_t* a){(void)to;(void)a;uint64_t* x=(uint64_t*)(intptr_t)a[0];uint64_t was;if(nx_atom_sub_U64(x,*(uint64_t*)(a+2),&was))nx_fail(0,"desbordamiento al restar");*(uint64_t*)to=was;}
static void nx_vm_raw_close(void* to,int64_t* a){(void)to;(void)a;nx_vm_list* l=(nx_vm_list*)(void*)(intptr_t)a[0];nx_blocks_close(NX_ADDR(l->p));}
static void nx_vm_raw_has(void* to,int64_t* a){(void)to;(void)a;nx_vm_list* l=(nx_vm_list*)(void*)(intptr_t)a[0];*(bool*)to=l->p&&nx_blocks_loose(NX_ADDR(l->p),l->c,a[2]);}
static void nx_vm_raw_loose(void* to,int64_t* a){(void)to;(void)a;nx_vm_list* l=(nx_vm_list*)(void*)(intptr_t)a[0];*(bool*)to=l->p&&NX_RAW(l->p)->loose;}
static void nx_vm_lock(void* to,int64_t* a){(void)to;(void)a;nx_lock((nx_busy*)(intptr_t)a[0],0);}
static void nx_vm_unlock(void* to,int64_t* a){(void)to;(void)a;nx_unlock((nx_busy*)(intptr_t)a[0]);}
static void nx_vm_area_open(void* to,int64_t* a){(void)to;(void)a;*(nx_i64*)to=nx_regions_open(0,a[0]);}
static void nx_vm_area_close(void* to,int64_t* a){(void)to;(void)a;nx_free((void*)(intptr_t)a[0]);}
static void nx_vm_area_left(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_regions_left(a[0]);}
static void nx_vm_area_room(void* to,int64_t* a){(void)to;(void)a;*(bool*)to=nx_regions_room(a[0],a[1],a[2],a[3]);}
static void nx_vm_area_full(void* to,int64_t* a){(void)to;(void)a;nx_regions_full(0,a[0]);}
static void nx_vm_drop_RawFile(void* to,int64_t* a){(void)to;(void)a;nx_res r=*(nx_res*)(intptr_t)a[0];if(r.id)nx_drop_RawFile(r);}
static void nx_vm_drop_RawDir(void* to,int64_t* a){(void)to;(void)a;nx_res r=*(nx_res*)(intptr_t)a[0];if(r.id)nx_drop_RawDir(r);}
static void nx_vm_drop_MockResource(void* to,int64_t* a){(void)to;(void)a;nx_res r=*(nx_res*)(intptr_t)a[0];if(r.id)nx_drop_MockResource(r);}
static void nx_vm_drop_MockBlockingResource(void* to,int64_t* a){(void)to;(void)a;nx_res r=*(nx_res*)(intptr_t)a[0];if(r.id)nx_drop_MockBlockingResource(r);}
static void nx_vm_drop_RawSocket(void* to,int64_t* a){(void)to;(void)a;nx_res r=*(nx_res*)(intptr_t)a[0];if(r.id)nx_drop_RawSocket(r);}
static void nx_vm_drop_RawProcess(void* to,int64_t* a){(void)to;(void)a;nx_res r=*(nx_res*)(intptr_t)a[0];if(r.id)nx_drop_RawProcess(r);}
static void nx_vm_finish(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_app_finish(a[0]);}
#define NX_VM(n) {#n,nx_vm_##n},
static const struct{const char* name;void(NX_ABI *run)(void*,int64_t*);} nx_vm_all[]={
/* De `std/`: lo escribe `nexo interno externas` */
NX_VM(app_detail)
NX_VM(app_exit)
NX_VM(app_exit_status)
NX_VM(app_exit_text)
NX_VM(app_interrupt)
NX_VM(app_last)
NX_VM(app_note)
NX_VM(arena_tag)
NX_VM(bytes_append)
NX_VM(cli_arg)
NX_VM(console_fill)
NX_VM(console_find)
NX_VM(console_flush)
NX_VM(console_take)
NX_VM(console_take_bytes)
NX_VM(console_terminal)
NX_VM(console_write)
NX_VM(console_write_bytes)
NX_VM(console_write_error)
NX_VM(dir_next)
NX_VM(dir_open)
NX_VM(env_folder)
NX_VM(env_get)
NX_VM(env_program)
NX_VM(f32_bits)
NX_VM(f32_of_bits)
NX_VM(f64_bits)
NX_VM(f64_of_bits)
NX_VM(file_finish)
NX_VM(file_open)
NX_VM(file_read)
NX_VM(file_write)
NX_VM(file_write_text)
NX_VM(float_unsign)
NX_VM(fs_kind)
NX_VM(fs_lock)
NX_VM(fs_make_dir)
NX_VM(fs_move)
NX_VM(fs_real)
NX_VM(fs_remove)
NX_VM(fs_remove_dir)
NX_VM(fs_rights)
NX_VM(fs_time)
NX_VM(hash_veils)
NX_VM(math_sqrt)
NX_VM(mock_env)
NX_VM(mock_id)
NX_VM(mock_log)
NX_VM(mock_next)
NX_VM(mock_print)
NX_VM(net_accept)
NX_VM(net_agree)
NX_VM(net_any)
NX_VM(net_find)
NX_VM(net_handle)
NX_VM(net_identity)
NX_VM(net_listen)
NX_VM(net_open)
NX_VM(net_opened)
NX_VM(net_port)
NX_VM(net_receive)
NX_VM(net_secure)
NX_VM(net_send)
NX_VM(net_send_text)
NX_VM(net_shut_write)
NX_VM(net_wait)
NX_VM(net_watch)
NX_VM(process_id)
NX_VM(process_own)
NX_VM(process_read)
NX_VM(process_start)
NX_VM(process_stop)
NX_VM(process_wait)
NX_VM(process_write)
NX_VM(spot_carried)
NX_VM(spot_enter)
NX_VM(spot_held)
NX_VM(spot_host)
NX_VM(spot_mark)
NX_VM(spot_nap)
NX_VM(spot_part)
NX_VM(spot_place)
NX_VM(spot_spent)
NX_VM(system_windows)
NX_VM(task_alarm)
NX_VM(task_clock)
NX_VM(task_close)
NX_VM(task_current)
NX_VM(task_end)
NX_VM(task_enter)
NX_VM(task_free)
NX_VM(task_new)
NX_VM(task_next)
NX_VM(task_open)
NX_VM(task_send)
NX_VM(task_settle)
NX_VM(task_short)
NX_VM(task_state)
NX_VM(task_stop)
NX_VM(task_stopped)
NX_VM(task_wake)
NX_VM(task_watch)
NX_VM(test_dir)
NX_VM(text_add_bytes)
NX_VM(text_alive)
NX_VM(text_append)
NX_VM(text_byte_at)
NX_VM(text_byte_len)
NX_VM(text_find_byte)
NX_VM(text_held)
NX_VM(text_is_utf8)
NX_VM(text_origin)
NX_VM(text_room)
NX_VM(text_slice)
NX_VM(text_to_bytes)
NX_VM(text_word_at)
NX_VM(time_cpu_ticks)
NX_VM(time_ticks)
NX_VM(time_unix_millis)
NX_VM(u64_high)
NX_VM(u64_leading)
NX_VM(u64_trailing)
/* Hasta aquí */
NX_VM(mock_open) NX_VM(mock_blocking_open) NX_VM(task_stopping) NX_VM(mock_inspect) NX_VM(task_keep) NX_VM(task_fetch) NX_VM(raw_reserve)
NX_VM(raw_resize) NX_VM(raw_tryroom) NX_VM(raw_zeros) NX_VM(raw_fill) NX_VM(raw_lanes) NX_VM(raw_release) NX_VM(raw_capacity) NX_VM(raw_live) NX_VM(raw_filled) NX_VM(raw_init)
NX_VM(raw_take) NX_VM(raw_span) NX_VM(raw_spot) NX_VM(raw_source) NX_VM(raw_mark) NX_VM(raw_disown) NX_VM(raw_age) NX_VM(raw_adopt)
NX_VM(raw_look) NX_VM(raw_open) NX_VM(raw_looked) NX_VM(raw_opened) NX_VM(raw_fence) NX_VM(raw_load_I32) NX_VM(raw_store_I32)
NX_VM(raw_cas_I32) NX_VM(raw_add_I32) NX_VM(raw_sub_I32) NX_VM(raw_load_I64) NX_VM(raw_store_I64) NX_VM(raw_cas_I64) NX_VM(raw_add_I64)
NX_VM(raw_sub_I64) NX_VM(raw_load_U32) NX_VM(raw_store_U32) NX_VM(raw_cas_U32) NX_VM(raw_add_U32) NX_VM(raw_sub_U32) NX_VM(raw_load_U64)
NX_VM(raw_store_U64) NX_VM(raw_cas_U64) NX_VM(raw_add_U64) NX_VM(raw_sub_U64) NX_VM(raw_close) NX_VM(raw_has) NX_VM(raw_loose) NX_VM(lock)
NX_VM(unlock) NX_VM(area_open) NX_VM(area_close) NX_VM(area_left) NX_VM(area_room) NX_VM(area_full) NX_VM(drop_RawFile) NX_VM(drop_RawDir)
NX_VM(drop_MockResource) NX_VM(drop_MockBlockingResource) NX_VM(drop_RawSocket) NX_VM(drop_RawProcess) NX_VM(finish)
{0,0}};
static int64_t nx_spot_find(const nx_str* s){int64_t i;for(i=0;nx_vm_all[i].name;i++)if((int64_t)strlen(nx_vm_all[i].name)==nx_str_n(s)&&!memcmp(nx_vm_all[i].name,nx_str_p(s),(size_t)nx_str_n(s)))return i;return -1;}
static NX_LOCAL jmp_buf* nx_vm_out; static NX_LOCAL char nx_vm_msg[600];
static NX_NORETURN void nx_vm_caught(nx_u64 at,const char* m){(void)at;snprintf(nx_vm_msg,sizeof nx_vm_msg,"%s",m);longjmp(*nx_vm_out,1);}
static void nx_spot_call(int64_t i,int64_t to,int64_t a){nx_vm_all[i].run((void*)(intptr_t)to,(int64_t*)(intptr_t)a);}
/* Lo mismo con lo que puede fallar: `false`, y el motivo lo da `nx_spot_said`. */
static bool nx_spot_try(int64_t i,int64_t to,int64_t a){
  jmp_buf j; nx_vm_out=&j; nx_catch=nx_vm_caught;
  if(setjmp(j)){nx_catch=0;return false;}
  nx_vm_all[i].run((void*)(intptr_t)to,(int64_t*)(intptr_t)a); nx_catch=0; return true;
}
/* La pila de cada hilo del programa: se aparta entera y se gasta según crece. Con un límite de memoria se conforma con menos, y deja otro tanto. */
#ifdef _WIN32
#define NX_VM_MAP(n) VirtualAlloc(NULL,(size_t)(n),MEM_RESERVE,PAGE_READWRITE)
#define NX_VM_UNMAP(p,n) VirtualFree(p,0,MEM_RELEASE)
static bool nx_spot_commit(int64_t at,int64_t n){return VirtualAlloc((void*)(intptr_t)at,(size_t)n,MEM_COMMIT,PAGE_READWRITE)!=NULL;}
#else
#include <sys/mman.h>
static void* nx_vm_map(size_t n){void* p=mmap(NULL,n,PROT_READ|PROT_WRITE,MAP_PRIVATE|MAP_ANON,-1,0);return p==MAP_FAILED?NULL:p;}
#define NX_VM_MAP(n) nx_vm_map((size_t)(n))
#define NX_VM_UNMAP(p,n) munmap(p,(size_t)(n))
static bool nx_spot_commit(int64_t at,int64_t n){(void)at;(void)n;return true;}
#endif
static int64_t nx_spot_reserve(int64_t* size){
  for(;*size>=1<<20;*size/=2){
    void *p=NX_VM_MAP(*size),*q=p?NX_VM_MAP(*size):NULL;
    if(q){NX_VM_UNMAP(q,*size);return (int64_t)(intptr_t)p;}
    if(p)NX_VM_UNMAP(p,*size);
  }
  nx_oom();
}
static void nx_spot_unreserve(int64_t at,int64_t n){(void)n;NX_VM_UNMAP((void*)(intptr_t)at,n);}
/* Lo que el runtime suelta por su cuenta es del intérprete: se le deja apuntado. */
static NX_LOCAL nx_i64s nx_vm_left;
static void nx_vm_late(void* f){if(nx_vm_left.n==nx_vm_left.c)NX_GROW(nx_vm_left.p,nx_vm_left.n,nx_vm_left.c,nx_i64);nx_vm_left.p[nx_vm_left.n++]=(int64_t)(intptr_t)f;}
static int64_t nx_spot_late(void){return (int64_t)(intptr_t)nx_vm_late;}
static void nx_spot_offline(void){nx_vm_offline=1;}
static int64_t nx_spot_left(void){return nx_vm_left.n?nx_vm_left.p[--nx_vm_left.n]:0;}
static uint64_t nx_spot_veil(void){return nx_hash_veil();}
static nx_str nx_spot_said(void){return nx_str_new(nx_vm_msg,(nx_i64)strlen(nx_vm_msg));}
/* ---- Recarga: avisar a los hilos del programa y pararlos ----
   De cada hilo, `s` es donde el intérprete deja dicho por dónde va; lo primero que hay ahí es el límite de su pila, y ponerlo a cero es llamarlo. */
static void nx_vm_nap(int us){
#ifdef _WIN32
  Sleep((DWORD)((us+999)/1000));
#else
  usleep((useconds_t)us);
#endif
}
#ifndef NX_HOT
NX_STATE void nx_hot_hold(void){
  do{NX_SHOW(nx_hot_me.still,1);while(NX_SEE(nx_hot_stop)==1)nx_vm_nap(50);NX_SHOW(nx_hot_me.still,0);nx_hot_fence();}while(NX_SEE(nx_hot_stop)==1);
}
#endif
#ifdef NX_USE_task_new
#define NX_VM_DEAL (&nx_tk)
#else
#define NX_VM_DEAL 0
#endif
/* Este hilo deja lo suyo en `at`; con 0, ya no hay nada. */
static void nx_spot_sit(int64_t at){
  nx_hot_seat* s; nx_gate_close(); for(s=nx_hot_room.first;s&&s!=&nx_hot_me;s=s->next){} nx_gate_open();
  if(!s)nx_hot_sit(NX_VM_DEAL);
  nx_hot_rest(); NX_SHOW(nx_hot_me.s,(void*)(intptr_t)at); nx_hot_back();
}
static int64_t nx_spot_see(int64_t at){return NX_SEE(*(int64_t*)(intptr_t)at);}
static void nx_spot_show(int64_t at,int64_t v){NX_SHOW(*(int64_t*)(intptr_t)at,v);nx_hot_fence();}
static void nx_spot_ring(void){nx_hot_seat* s; nx_hot_fence(); nx_gate_close(); for(s=nx_hot_room.first;s;s=s->next){void* at=NX_SEE(s->s); if(at)NX_SHOW(*(int64_t*)at,0);} nx_gate_open();}
/* Espera a que estén todos quietos, 30 ms como mucho. Después, pase lo que pase, `nx_spot_go`. */
static bool nx_spot_stop(void){
  int t; nx_hot_seat* s; bool yes=false;
  NX_SHOW(nx_hot_stop,1); nx_spot_ring();
  for(t=0;t<150&&!yes;t++){
    yes=NX_READ(&nx_hot_room.coming)==0;
    nx_gate_close(); for(s=nx_hot_room.first;s;s=s->next)if(!NX_SEE(s->still))yes=false; nx_gate_open();
    if(!yes)nx_vm_nap(200);
  }
  return yes;
}
static void nx_spot_go(void){nx_hot_fence();NX_SHOW(nx_hot_stop,0);}
static bool nx_spot_stopping(void){return NX_SEE(nx_hot_stop)==1;}
static void nx_spot_hold(void){if(NX_SEE(nx_hot_stop)==1)nx_hot_hold();}
/* Con todos parados: lo de cada hilo, y los trabajos de todas las tareas. -1: no hay más. */
static int64_t nx_spot_seat(int64_t i){nx_hot_seat* s=nx_hot_room.first; while(s&&i-->0)s=s->next; return s?(int64_t)(intptr_t)s->s:-1;}
static int64_t nx_spot_work(int64_t n){
#ifdef NX_USE_task_new
  nx_hot_seat* s; nx_i64 i;
  for(s=nx_hot_room.first;s;s=s->next){nx_deal* d=(nx_deal*)s->tasks; for(i=0;d&&i<d->n;i++)if(d->slots[i].state&&d->slots[i].work&&n--==0)return (int64_t)(intptr_t)d->slots[i].work;}
#ifdef NX_THREADS
  for(i=0;i<NX_HOMES;i++){nx_post* p; for(p=nx_homes[i].first;p;p=p->next)if(p->work&&n--==0)return (int64_t)(intptr_t)p->work;}
#endif
#endif
  return -1;
}
static int64_t nx_spot_host(void){
#ifdef _WIN32
  int64_t n=2;
#elif defined(__APPLE__)
  int64_t n=1;
#else
  int64_t n=0;
#endif
#if defined(__aarch64__)||defined(_M_ARM64)
  n+=10;
#endif
  return n;
}
#if defined(NX_USE_spot_mark)||defined(NX_USE_spot_enter)||defined(NX_USE_spot_place)
#ifdef _WIN32
static wchar_t* nx_vm_wide(const nx_str* s){char* z=nx_str_cz(s);int n=MultiByteToWideChar(CP_UTF8,0,z,-1,0,0);wchar_t* w=(wchar_t*)nx_alloc((size_t)n*sizeof *w);MultiByteToWideChar(CP_UTF8,0,z,-1,w,n);nx_free(z);return w;}
#endif
#endif
#ifdef NX_USE_spot_place
static bool nx_spot_place(const nx_str* a,const nx_str* b){
#ifdef _WIN32
  wchar_t *x=nx_vm_wide(a),*y=nx_vm_wide(b); bool ok=MoveFileExW(x,y,MOVEFILE_REPLACE_EXISTING); nx_free(x); nx_free(y); return ok;
#else
  char *x=nx_str_cz(a),*y=nx_str_cz(b); bool ok=!rename(x,y); nx_free(x); nx_free(y); return ok;
#endif
}
#endif
#ifdef NX_USE_spot_enter
static bool nx_spot_enter(const nx_str* s){
#ifdef _WIN32
  wchar_t* w=nx_vm_wide(s); bool ok=SetCurrentDirectoryW(w); nx_free(w); return ok;
#else
  char* z=nx_str_cz(s); bool ok=!chdir(z); nx_free(z); return ok;
#endif
}
#endif
/* how: 0, la fecha de ahora; 1, solo para quien lo hizo; 2, ¿es de solo lectura?; 3, ¿es un enlace? */
#ifdef NX_USE_spot_mark
static int64_t nx_spot_mark(const nx_str* s,int64_t how){
  int64_t out=0;
#ifdef _WIN32
  wchar_t* w=nx_vm_wide(s); HANDLE h; FILETIME t; DWORD a;
  if(!how&&(h=CreateFileW(w,FILE_WRITE_ATTRIBUTES,FILE_SHARE_READ|FILE_SHARE_WRITE|FILE_SHARE_DELETE,0,OPEN_EXISTING,0,0))!=INVALID_HANDLE_VALUE){GetSystemTimeAsFileTime(&t);SetFileTime(h,0,0,&t);CloseHandle(h);}
  if(how>=2&&(a=GetFileAttributesW(w))!=INVALID_FILE_ATTRIBUTES)out=(a&(how==2?FILE_ATTRIBUTE_READONLY:FILE_ATTRIBUTE_REPARSE_POINT))!=0;
  nx_free(w);
#else
  char* z=nx_str_cz(s); struct stat st;
  if(how==0)utimensat(AT_FDCWD,z,0,0); else if(how==1)out=chmod(z,0700); else if(how==2)out=!stat(z,&st)&&!(st.st_mode&0222); else out=!lstat(z,&st)&&S_ISLNK(st.st_mode);
  nx_free(z);
#endif
  return out;
}
#endif
/* Cuánto tarda cada parte de una compilación: el tiempo cuenta en una sola, la última que se abrió. */
#if defined(NX_USE_spot_part)||defined(NX_USE_spot_spent)
static NX_LOCAL struct{int64_t now,since,spent[16];} nx_parts={-1,0,{0}};
static int64_t nx_spot_part(int64_t to){
  int64_t from=nx_parts.now,t; if((from<0&&to)||to<0||to>15)return -1;
  t=nx_clock(); if(from>=0)nx_parts.spent[from]+=t-nx_parts.since; nx_parts.now=to; nx_parts.since=t; return from;
}
static int64_t nx_spot_spent(int64_t part){return part<0||part>15?0:nx_parts.spent[part];}
#endif
/* La memoria que ocupa un proceso, en bytes, o -1. Con 0, lo más que ocupó este; con -1, lo más que ocupó uno de los que lanzó, o 0 si no se sabe. */
#ifdef NX_USE_spot_held
#ifdef _WIN32
typedef struct{DWORD size,faults;SIZE_T peak,now,quotas[4],used,most;}nx_held; __declspec(dllimport) BOOL WINAPI K32GetProcessMemoryInfo(HANDLE,nx_held*,DWORD);
static int64_t nx_spot_held(int64_t id){
  nx_held x; HANDLE h; int64_t out=-1; if(id<0)return 0;
  h=id?OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION,0,(DWORD)id):GetCurrentProcess(); if(!h)return -1;
  memset(&x,0,sizeof x); x.size=sizeof x; if(K32GetProcessMemoryInfo(h,&x,sizeof x))out=(int64_t)(id?x.used:x.most);
  if(id)CloseHandle(h); return out;
}
#else
#include <sys/resource.h>
#ifdef __APPLE__
extern int proc_pid_rusage(int pid,int flavor,void* out);
#endif
static int64_t nx_spot_held(int64_t id){
  if(id<=0){struct rusage u; if(getrusage(id?RUSAGE_CHILDREN:RUSAGE_SELF,&u))return 0;
#ifdef __APPLE__
    return (int64_t)u.ru_maxrss;
#else
    return (int64_t)u.ru_maxrss*1024;
#endif
  }
#ifdef __APPLE__
  {uint64_t v[12]={0}; return proc_pid_rusage((int)id,0,v)?-1:(int64_t)v[9];}
#elif defined(__linux__)
  {char z[64],b[128]; long long all,now; ssize_t n; int f; snprintf(z,sizeof z,"/proc/%lld/statm",(long long)id); f=open(z,O_RDONLY|O_CLOEXEC); if(f<0)return -1;
   n=read(f,b,sizeof b-1); close(f); b[n>0?n:0]=0; return sscanf(b,"%lld %lld",&all,&now)==2?(int64_t)now*sysconf(_SC_PAGESIZE):-1;}
#else
  return -1;
#endif
}
#endif
#endif
static void nx_spot_nap(int64_t us){nx_vm_nap((int)us);}
/* Un hilo que no es del programa hace ese trabajo. Como el primero, se conforma con menos pila si no queda sitio. Falso: el sistema no da más. */
#if defined(NX_USE_spot_alone)&&defined(NX_THREADS)
static size_t nx_vm_room=NX_STACK_BYTES;
static void nx_vm_aside(nx_future* b){size_t n=nx_vm_room;nx_stack_limit=nx_sp()-n+NX_MARGIN_OF(n);b->run(b);b->drop(b);nx_heap_leave();}
#ifdef _WIN32
static DWORD WINAPI nx_vm_apart(LPVOID x){nx_vm_aside((nx_future*)x);return 0;}
#else
static void* nx_vm_apart(void* x){sigset_t all;sigfillset(&all);pthread_sigmask(SIG_BLOCK,&all,0);nx_vm_aside((nx_future*)x);return 0;}
#endif
static bool nx_spot_alone(int64_t id){
  nx_task* t=nx_task_slot(id); nx_future* b=t->work; bool ok; t->work=0; nx_task_free(id);
#ifdef _WIN32
  {HANDLE h=CreateThread(NULL,NX_STACK_BYTES,nx_vm_apart,b,STACK_SIZE_PARAM_IS_A_RESERVATION,NULL); ok=h!=NULL; if(ok)CloseHandle(h);}
#else
  for(;;nx_vm_room/=4){
    pthread_attr_t a; pthread_t h; bool last=nx_vm_room/4<NX_STACK_LEAST; size_t all=nx_vm_room+nx_vm_room/2; void* p=NX_VM_MAP(all);
    if(p)NX_VM_UNMAP(p,all);
    ok=(p||last)&&!pthread_attr_init(&a)&&!pthread_attr_setstacksize(&a,nx_vm_room)&&!pthread_create(&h,&a,nx_vm_apart,b);
    if(ok)pthread_detach(h);
    if(ok||last)break;
  }
#endif
  if(!ok)b->drop(b);
  return ok;
}
#endif
/* Los archivos que el compilador en Nexo lleva dentro: nombre, datos y así hasta un nulo. Lo escribe `carried.n`; la primera palabra es el tamaño. */
#ifdef NX_USE_spot_carried
#ifdef NX_CARRIED
extern const void* const nx_carried[];
#else
static const void* const nx_carried[]={0};
#endif
static nx_str nx_spot_carried(const nx_str* name){
  const void* const* x; char* z=nx_str_cz(name); nx_str s=nx_str_new("",0);
  for(x=nx_carried;*x;x+=2)if(!strcmp((const char*)x[0],z)){const uint64_t* d=(const uint64_t*)x[1];s=nx_str_new((const char*)(d+1),(int64_t)d[0]);break;}
  nx_free(z); return s;
}
#endif
/* ---- La consola interactiva ---- */
/* Ctrl+C para la entrada que se está ejecutando, no la sesión. La segunda vez, si la entrada no llega a enterarse (espera a la red, por ejemplo),
   sale. Sin nada en marcha, olvida lo que se llevaba escrito. */
#ifdef NX_USE_spot_cut
static volatile int64_t nx_vm_busy,nx_vm_gone,nx_vm_desk;
static const char* nx_vm_attend(void){
  if(!NX_SEE(nx_vm_busy)){NX_SHOW(nx_vm_gone,1);return "\nnexo> ";}
  if(NX_SEE(nx_vm_cut))return 0;
  NX_SHOW(nx_vm_cut,1); return "\n";
}
#ifdef _WIN32
static BOOL WINAPI nx_vm_break(DWORD kind){const char* t; if(kind!=CTRL_C_EVENT)return 0; t=nx_vm_attend(); if(!t)return 0; {DWORD n; WriteFile(GetStdHandle(STD_OUTPUT_HANDLE),t,(DWORD)strlen(t),&n,0);} return 1;}
#else
#include <signal.h>
static void nx_vm_break(int s){const char* t=nx_vm_attend(); (void)s; if(!t)_exit(130); if(write(1,t,strlen(t))<0){}}
#endif
/* how: 0, atender a Ctrl+C; 1 y 2, empieza y acaba una entrada; 3, ¿hay que olvidar lo escrito?; 4, dónde se ve si hay que dejar la entrada; 5, desde ahora esto es una consola. */
static int64_t nx_spot_cut(int64_t how){
  int64_t r=0;
  if(how==0){
#ifdef _WIN32
    SetConsoleCtrlHandler(nx_vm_break,1);
#else
    signal(SIGINT,nx_vm_break);
#endif
  }else if(how==1){NX_SHOW(nx_vm_cut,0);NX_SHOW(nx_vm_busy,1);}else if(how==2){NX_SHOW(nx_vm_busy,0);NX_SHOW(nx_vm_cut,0);}
  else if(how==3){r=NX_SEE(nx_vm_gone);NX_SHOW(nx_vm_gone,0);}else if(how==5)NX_SHOW(nx_vm_desk,1);else r=(int64_t)(intptr_t)&nx_vm_cut;
  return r;
}
#endif
/* Falla un hilo de los de la consola: los demás dejan lo que hacen en cuanto lo ven, y quien los lanzó espera a que estén fuera. */
#ifdef NX_USE_spot_fell
static char* nx_vm_fall; /* por qué: lo dice el primero */
static struct nx_vm_left{struct nx_vm_left* next;int64_t base,size,word;}* nx_vm_rests; /* las pilas, que se sueltan con todos fuera: otro puede tener algo prestado de ahí */
static void nx_vm_hush(void){
  int64_t i; nx_gate_close(); NX_SHOW(nx_vm_cut,1);
  for(i=0;i<nx_home_n;i++){struct nx_home* h=nx_homes+i;if(h->polling)h->shake(h);else nx_spot_ring_bell(i);}
  nx_gate_open();
}
static bool nx_spot_fell(const nx_str* why,int64_t base,int64_t size,int64_t word){
  struct nx_vm_left* l; char* z;
  if(!NX_SEE(nx_vm_desk))return false;
  l=(struct nx_vm_left*)nx_zalloc(sizeof *l); z=nx_str_cz(why); l->base=base; l->size=size; l->word=word;
  nx_gate_close(); if(!nx_vm_fall){nx_vm_fall=z;z=0;} l->next=nx_vm_rests; nx_vm_rests=l; nx_gate_open();
  nx_free(z); nx_vm_hush(); return true;
}
static nx_str nx_spot_fallen(void){
  char* z; nx_str s; nx_gate_close(); z=nx_vm_fall; nx_vm_fall=0; nx_gate_open();
  s=nx_str_new(z?z:"",z?(int64_t)strlen(z):0); nx_free(z); return s;
}
/* Cuántos hilos ha dejado, o -1 si en unos segundos alguno no se entera, porque espera a algo de fuera. */
static int64_t nx_spot_halt(void){
  int64_t i,n=0,waits=0; nx_post* p; struct nx_vm_left* l;
  if(nx_tk.split){
    nx_vm_hush();
    for(i=1;i<NX_SEE(nx_home_n);i++)while(!NX_SEE(nx_homes[i].gone)){if(++waits>3000)return -1;nx_task_nap(1);}
    n=nx_home_n;
    for(i=0;i<n;i++){
      if(i)nx_spot_join(i);
      while((p=nx_homes[i].first)!=0){nx_homes[i].first=p->next;nx_free(p->text);nx_free(p);}
      nx_homes[i].last=0; nx_homes[i].idle=0;
    }
    NX_ADD(&nx_home_n,-n); nx_town.idle=0; nx_town.stuck=0; nx_tk.split=0; NX_SHOW(nx_vm_cut,0);
    if(nx_tk.leave)nx_tk.leave();
  }
  while((l=nx_vm_rests)!=0){nx_vm_rests=l->next;NX_VM_UNMAP((void*)(intptr_t)l->base,l->size);nx_free((void*)(intptr_t)l->word);nx_free(l);}
  return n;
}
#endif
/* Falló una entrada: se cierra lo abierto que ninguna variable tiene, y se olvidan las tareas a medias. `false`: hay otros hilos en ello. */
#if defined(NX_USE_spot_spare)||defined(NX_USE_spot_shut)
static struct{nx_live* p; size_t n,c;} nx_vm_kept;
static void nx_spot_spare(const nx_str* kind,int64_t at){
  static const struct{const char* name; void (NX_ABI *drop)(nx_res);} all[]={{"RawFile",nx_drop_RawFile},{"RawDir",nx_drop_RawDir},{"RawSocket",nx_drop_RawSocket},
    {"RawProcess",nx_drop_RawProcess},{"MockResource",nx_drop_MockResource},{"MockBlockingResource",nx_drop_MockResource}};
  size_t i; char* z=nx_str_cz(kind); nx_live x; x.r=*(nx_res*)(intptr_t)at; x.of=0; x.drop=0;
  for(i=0;i<sizeof all/sizeof *all;i++)if(!strcmp(all[i].name,z))x.drop=all[i].drop;
  nx_free(z);
  if(nx_vm_kept.n==nx_vm_kept.c){nx_vm_kept.c=nx_vm_kept.c?nx_vm_kept.c*2:16;nx_vm_kept.p=(nx_live*)nx_realloc(nx_vm_kept.p,nx_vm_kept.c*sizeof *nx_vm_kept.p);}
  nx_vm_kept.p[nx_vm_kept.n++]=x;
}
static bool nx_spot_shut(void){
  size_t i,k,n=nx_open_n; nx_live* all;
#ifdef NX_USE_task_new
  if(nx_tk.split)return false;
  nx_tk.slots=0; nx_tk.n=nx_tk.c=0; memset(&nx_tk.spare,0,sizeof nx_tk.spare); memset(&nx_tk.quits,0,sizeof nx_tk.quits); nx_tk.top=nx_tk.base=0;
#endif
  all=(nx_live*)nx_alloc((n+1)*sizeof *all); if(n)memcpy(all,nx_opened,n*sizeof *all);
  for(i=n;i-->0;){
    bool kept=false; for(k=0;k<nx_vm_kept.n;k++)if(nx_vm_kept.p[k].r.id==all[i].r.id&&nx_vm_kept.p[k].drop==all[i].drop)kept=true;
    if(!kept)all[i].drop(all[i].r);
  }
  nx_free(all); nx_vm_kept.n=0; return true;
}
#endif
/* Acaba el programa como un fallo de los de un ejecutable. */
/* Los `n` primeros argumentos son del intérprete, y el programa no los ve. En Windows se leen de la línea entera. */
#ifdef _WIN32
static void nx_spot_args(int64_t n){nx_argc=-(int)n;}
#else
static void nx_spot_args(int64_t n){char* z=nx_argv[0];nx_argv+=n;nx_argc-=(int)n;nx_argv[0]=z;}
#endif
static void nx_spot_quit(const nx_str* s,int64_t code){char* z=nx_str_cz(s);nx_out_flush();if(code==101)nx_close_all();if(*z)fprintf(stderr,"%s\n",z);fflush(stderr);if(code!=101)code=nx_finish((int)code);fflush(stdout);_Exit((int)code);}
#endif
