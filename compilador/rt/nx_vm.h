/* ---- Llamar a lo de fuera por su número, para el intérprete escrito en Nexo ----
   Lo usa std/raw.n. Los programas que no lo piden no llevan nada de esto. */
#ifdef NX_USE_spot_find
#define nx_vm_bytes(to,x) do{__typeof__(x) r_=x;memcpy(to,&r_,sizeof r_);}while(0)
#include <setjmp.h>
typedef struct{void* p;nx_i64 n,c;} nx_vm_list;
static void nx_vm_arena_tag(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_arena_tag();}
static void nx_vm_cli_arg(void* to,int64_t* a){(void)to;(void)a;*(bool*)to=nx_cli_arg(*(int64_t*)(a+0),*(void**)(a+1));}
static void nx_vm_app_exit(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_app_exit(*(void**)(a+0),*(int64_t*)(a+1),*(bool*)(a+2));}
static void nx_vm_app_exit_status(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_app_exit_status(*(int64_t*)(a+0));}
static void nx_vm_console_write(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_console_write(*(void**)(a+0),*(bool*)(a+1));}
static void nx_vm_console_write_bytes(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_console_write_bytes(**(nx_part**)(a+0));}
static void nx_vm_console_flush(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_console_flush();}
static void nx_vm_console_find(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_console_find(*(int64_t*)(a+0),*(int64_t*)(a+1),*(void**)(a+2),*(void**)(a+3));}
static void nx_vm_console_fill(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_console_fill(*(int64_t*)(a+0));}
static void nx_vm_console_take(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_console_take(*(void**)(a+0),*(int64_t*)(a+1),*(int64_t*)(a+2),*(int64_t*)(a+3));}
static void nx_vm_console_terminal(void* to,int64_t* a){(void)to;(void)a;*(bool*)to=nx_console_terminal(*(int64_t*)(a+0));}
static void nx_vm_console_take_bytes(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_console_take_bytes(*(void**)(a+0),*(int64_t*)(a+1));}
static void nx_vm_env_get(void* to,int64_t* a){(void)to;(void)a;*(bool*)to=nx_env_get(*(void**)(a+0),*(void**)(a+1));}
static void nx_vm_env_folder(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_env_folder(*(void**)(a+0));}
static void nx_vm_env_program(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_env_program(*(void**)(a+0));}
static void nx_vm_fs_kind(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_fs_kind(*(void**)(a+0),*(void**)(a+1));}
static void nx_vm_fs_make_dir(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_fs_make_dir(*(void**)(a+0));}
static void nx_vm_fs_remove(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_fs_remove(*(void**)(a+0));}
static void nx_vm_fs_remove_dir(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_fs_remove_dir(*(void**)(a+0));}
static void nx_vm_fs_move(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_fs_move(*(void**)(a+0),*(void**)(a+1));}
static void nx_vm_fs_real(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_fs_real(*(void**)(a+0),*(void**)(a+1));}
static void nx_vm_fs_time(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_fs_time(*(void**)(a+0),*(void**)(a+1));}
static void nx_vm_fs_rights(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_fs_rights(*(void**)(a+0),*(void**)(a+1));}
static void nx_vm_fs_lock(void* to,int64_t* a){(void)to;(void)a;*(bool*)to=nx_fs_lock(*(void**)(a+0),*(bool*)(a+1));}
static void nx_vm_file_open(void* to,int64_t* a){(void)to;(void)a;__typeof__(nx_file_open(*(void**)(a+0),*(int64_t*)(a+1),*(void**)(a+2))) r=nx_file_open(*(void**)(a+0),*(int64_t*)(a+1),*(void**)(a+2));memcpy(to,&r,sizeof r);}
static void nx_vm_file_read(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_file_read(*(void**)(a+0),*(int64_t*)(a+1),*(void**)(a+2));}
static void nx_vm_file_write(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_file_write(*(void**)(a+0),**(nx_part**)(a+1));}
static void nx_vm_file_finish(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_file_finish(*(void**)(a+0));}
static void nx_vm_file_write_text(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_file_write_text(*(void**)(a+0),*(void**)(a+1),*(int64_t*)(a+2));}
static void nx_vm_dir_open(void* to,int64_t* a){(void)to;(void)a;__typeof__(nx_dir_open(*(void**)(a+0),*(void**)(a+1))) r=nx_dir_open(*(void**)(a+0),*(void**)(a+1));memcpy(to,&r,sizeof r);}
static void nx_vm_dir_next(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_dir_next(*(void**)(a+0),*(void**)(a+1));}
static void nx_vm_app_interrupt(void* to,int64_t* a){(void)to;(void)a;*(bool*)to=nx_app_interrupt(*(int64_t*)(a+0));}
static void nx_vm_task_current(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_task_current();}
static void nx_vm_task_wake(void* to,int64_t* a){(void)to;(void)a;nx_task_wake(*(int64_t*)(a+0));}
static void nx_vm_task_alarm(void* to,int64_t* a){(void)to;(void)a;nx_task_alarm(*(int64_t*)(a+0));}
static void nx_vm_task_clock(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_task_clock();}
static void nx_vm_f32_bits(void* to,int64_t* a){(void)to;(void)a;*(uint32_t*)to=nx_f32_bits(*(float*)(a+0));}
static void nx_vm_f32_of_bits(void* to,int64_t* a){(void)to;(void)a;*(float*)to=nx_f32_of_bits(*(uint32_t*)(a+0));}
static void nx_vm_u64_leading(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_u64_leading(*(uint64_t*)(a+0));}
static void nx_vm_u64_trailing(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_u64_trailing(*(uint64_t*)(a+0));}
static void nx_vm_u64_high(void* to,int64_t* a){(void)to;(void)a;*(uint64_t*)to=nx_u64_high(*(uint64_t*)(a+0),*(uint64_t*)(a+1));}
static void nx_vm_math_sqrt(void* to,int64_t* a){(void)to;(void)a;*(double*)to=nx_math_sqrt(*(double*)(a+0));}
static void nx_vm_net_find(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_net_find(*(void**)(a+0),*(void**)(a+1));}
static void nx_vm_net_listen(void* to,int64_t* a){(void)to;(void)a;__typeof__(nx_net_listen(*(void**)(a+0),*(int64_t*)(a+1),*(void**)(a+2))) r=nx_net_listen(*(void**)(a+0),*(int64_t*)(a+1),*(void**)(a+2));memcpy(to,&r,sizeof r);}
static void nx_vm_net_open(void* to,int64_t* a){(void)to;(void)a;__typeof__(nx_net_open(*(void**)(a+0),*(int64_t*)(a+1),*(int64_t*)(a+2),*(void**)(a+3))) r=nx_net_open(*(void**)(a+0),*(int64_t*)(a+1),*(int64_t*)(a+2),*(void**)(a+3));memcpy(to,&r,sizeof r);}
static void nx_vm_net_opened(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_net_opened(*(void**)(a+0));}
static void nx_vm_net_accept(void* to,int64_t* a){(void)to;(void)a;__typeof__(nx_net_accept(*(void**)(a+0),*(void**)(a+1),*(void**)(a+2))) r=nx_net_accept(*(void**)(a+0),*(void**)(a+1),*(void**)(a+2));memcpy(to,&r,sizeof r);}
static void nx_vm_net_port(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_net_port(*(void**)(a+0));}
static void nx_vm_net_receive(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_net_receive(*(void**)(a+0),*(int64_t*)(a+1),*(void**)(a+2));}
static void nx_vm_net_send(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_net_send(*(void**)(a+0),**(nx_part**)(a+1));}
static void nx_vm_net_send_text(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_net_send_text(*(void**)(a+0),*(void**)(a+1),*(int64_t*)(a+2));}
static void nx_vm_net_shut_write(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_net_shut_write(*(void**)(a+0));}
static void nx_vm_net_wait(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_net_wait(*(void**)(a+0),*(bool*)(a+1),*(int64_t*)(a+2));}
static void nx_vm_net_any(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_net_any(*(void**)(a+0),*(int64_t*)(a+1));}
static void nx_vm_net_handle(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_net_handle(*(void**)(a+0));}
static void nx_vm_net_watch(void* to,int64_t* a){(void)to;(void)a;nx_net_watch(*(void**)(a+0),*(bool*)(a+1),*(int64_t*)(a+2));}
static void nx_vm_time_ticks(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_time_ticks();}
static void nx_vm_net_secure(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_net_secure(*(void**)(a+0),*(void**)(a+1),*(void**)(a+2),*(bool*)(a+3));}
static void nx_vm_net_agree(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_net_agree(*(void**)(a+0));}
static void nx_vm_net_identity(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_net_identity(*(void**)(a+0),*(void**)(a+1),*(void**)(a+2));}
static void nx_vm_text_byte_at(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_text_byte_at(*(void**)(a+0),*(int64_t*)(a+1));}
static void nx_vm_text_room(void* to,int64_t* a){(void)to;(void)a;nx_text_room(*(void**)(a+0),*(int64_t*)(a+1));}
static void nx_vm_text_held(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_text_held(*(void**)(a+0));}
static void nx_vm_text_slice(void* to,int64_t* a){(void)to;(void)a;*(nx_str*)to=nx_text_slice(*(void**)(a+0),*(int64_t*)(a+1),*(int64_t*)(a+2));}
static void nx_vm_f64_bits(void* to,int64_t* a){(void)to;(void)a;*(uint64_t*)to=nx_f64_bits(*(double*)(a+0));}
static void nx_vm_f64_of_bits(void* to,int64_t* a){(void)to;(void)a;*(double*)to=nx_f64_of_bits(*(uint64_t*)(a+0));}
static void nx_vm_text_word_at(void* to,int64_t* a){(void)to;(void)a;*(uint64_t*)to=nx_text_word_at(*(void**)(a+0),*(int64_t*)(a+1));}
static void nx_vm_text_byte_len(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_text_byte_len(*(void**)(a+0));}
static void nx_vm_text_find_byte(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_text_find_byte(*(void**)(a+0),*(int64_t*)(a+1),*(int64_t*)(a+2),*(int64_t*)(a+3));}
static void nx_vm_text_append(void* to,int64_t* a){(void)to;(void)a;nx_text_append(*(void**)(a+0),*(void**)(a+1));}
static void nx_vm_text_to_bytes(void* to,int64_t* a){(void)to;(void)a;nx_vm_bytes(to,nx_text_to_bytes(*(void**)(a+0)));}
static void nx_vm_text_add_bytes(void* to,int64_t* a){(void)to;(void)a;*(bool*)to=nx_text_add_bytes(*(void**)(a+0),**(nx_part**)(a+1));}
static void nx_vm_bytes_append(void* to,int64_t* a){(void)to;(void)a;nx_bytes_append(*(void**)(a+0),*(void**)(a+1),*(int64_t*)(a+2),*(int64_t*)(a+3));}
static void nx_vm_app_note(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_app_note(*(void**)(a+0),*(int64_t*)(a+1));}
static void nx_vm_app_last(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_app_last();}
static void nx_vm_app_detail(void* to,int64_t* a){(void)to;(void)a;*(nx_str*)to=nx_app_detail();}
static void nx_vm_app_exit_text(void* to,int64_t* a){(void)to;(void)a;*(nx_str*)to=nx_app_exit_text(*(int64_t*)(a+0));}
static void nx_vm_console_write_error(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_console_write_error(*(void**)(a+0));}
static void nx_vm_system_windows(void* to,int64_t* a){(void)to;(void)a;*(bool*)to=nx_system_windows();}
static void nx_vm_mock_env(void* to,int64_t* a){(void)to;(void)a;*(nx_str*)to=nx_mock_env();}
static void nx_vm_mock_next(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_mock_next(*(int64_t*)(a+0));}
static void nx_vm_mock_id(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_mock_id(*(void**)(a+0));}
static void nx_vm_mock_log(void* to,int64_t* a){(void)to;(void)a;nx_mock_log(*(void**)(a+0));}
static void nx_vm_process_start(void* to,int64_t* a){(void)to;(void)a;__typeof__(nx_process_start(*(void**)(a+0),*(void**)(a+1),*(void**)(a+2),*(int64_t*)(a+3),*(void**)(a+4))) r=nx_process_start(*(void**)(a+0),*(void**)(a+1),*(void**)(a+2),*(int64_t*)(a+3),*(void**)(a+4));memcpy(to,&r,sizeof r);}
static void nx_vm_process_id(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_process_id(*(void**)(a+0));}
static void nx_vm_process_wait(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_process_wait(*(void**)(a+0),*(int64_t*)(a+1),*(void**)(a+2));}
static void nx_vm_process_read(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_process_read(*(void**)(a+0),*(void**)(a+1));}
static void nx_vm_process_stop(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_process_stop(*(void**)(a+0));}
static void nx_vm_process_own(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_process_own();}
static void nx_vm_task_hire(void* to,int64_t* a){(void)to;(void)a;nx_task_hire(*(int64_t*)(a+0));}
static void nx_vm_task_open(void* to,int64_t* a){(void)to;(void)a;nx_task_open();}
static void nx_vm_task_close(void* to,int64_t* a){(void)to;(void)a;nx_task_close();}
static void nx_vm_task_new(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_task_new();}
static void nx_vm_task_free(void* to,int64_t* a){(void)to;(void)a;nx_task_free(*(int64_t*)(a+0));}
static void nx_vm_task_next(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_task_next();}
static void nx_vm_task_enter(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_task_enter(*(int64_t*)(a+0));}
static void nx_vm_task_state(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_task_state(*(int64_t*)(a+0));}
static void nx_vm_task_end(void* to,int64_t* a){(void)to;(void)a;nx_task_end(*(int64_t*)(a+0),*(int64_t*)(a+1));}
static void nx_vm_task_stop(void* to,int64_t* a){(void)to;(void)a;nx_task_stop(*(int64_t*)(a+0));}
static void nx_vm_task_stopped(void* to,int64_t* a){(void)to;(void)a;*(bool*)to=nx_task_stopped(*(int64_t*)(a+0));}
static void nx_vm_task_short(void* to,int64_t* a){(void)to;(void)a;*(bool*)to=nx_task_short();}
static void nx_vm_task_send(void* to,int64_t* a){(void)to;(void)a;nx_task_send(*(int64_t*)(a+0));}
static void nx_vm_task_settle(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_task_settle(*(int64_t*)(a+0));}
static void nx_vm_task_watch(void* to,int64_t* a){(void)to;(void)a;nx_task_watch(*(int64_t*)(a+0));}
static void nx_vm_test_dir(void* to,int64_t* a){(void)to;(void)a;*(nx_str*)to=nx_test_dir();}
static void nx_vm_text_is_utf8(void* to,int64_t* a){(void)to;(void)a;*(bool*)to=nx_text_is_utf8(**(nx_part**)(a+0));}
static void nx_vm_time_unix_millis(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_time_unix_millis();}
static void nx_vm_time_cpu_ticks(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_time_cpu_ticks();}
static void nx_vm_mock_open(void* to,int64_t* a){(void)to;(void)a;*(nx_res*)to=nx_mock_open(a[0]);}
static void nx_vm_mock_blocking_open(void* to,int64_t* a){(void)to;(void)a;*(nx_res*)to=nx_mock_blocking_open(a[0]);}
static void nx_vm_task_stopping(void* to,int64_t* a){(void)to;(void)a;*(bool*)to=nx_task_stopping();}
static void nx_vm_mock_inspect(void* to,int64_t* a){(void)to;(void)a;nx_mock_inspect((nx_res*)(intptr_t)a[0]);}
static void nx_vm_task_keep(void* to,int64_t* a){(void)to;(void)a;nx_task_keep(a[0],(nx_future*)(intptr_t)a[1]);}
static void nx_vm_task_fetch(void* to,int64_t* a){(void)to;(void)a;*(nx_future**)to=nx_task_fetch(a[0]);}
static void nx_vm_raw_reserve(void* to,int64_t* a){(void)to;(void)a;nx_vm_list* l=(nx_vm_list*)(void*)(intptr_t)a[0];*(bool*)to=nx_raw_open(&l->p,&l->n,&l->c,(size_t)a[1],a[2],a[3]);}
static void nx_vm_raw_resize(void* to,int64_t* a){(void)to;(void)a;nx_vm_list* l=(nx_vm_list*)(void*)(intptr_t)a[0];*(bool*)to=nx_raw_resize(0,&l->p,&l->n,&l->c,(size_t)a[1],a[2]);}
static void nx_vm_raw_tryroom(void* to,int64_t* a){(void)to;(void)a;nx_vm_list* l=(nx_vm_list*)(void*)(intptr_t)a[0];*(bool*)to=a[2]<=l->c-l->n||nx_array_try(&l->p,&l->c,l->n,a[2],(size_t)a[1]);}
static void nx_vm_raw_release(void* to,int64_t* a){(void)to;(void)a;nx_vm_list* l=(nx_vm_list*)(void*)(intptr_t)a[0];nx_raw_free(0,l->p,l->n);l->p=0;l->n=l->c=0;}
static void nx_vm_raw_capacity(void* to,int64_t* a){(void)to;(void)a;nx_vm_list* l=(nx_vm_list*)(void*)(intptr_t)a[0];*(int64_t*)to=l->c;}
static void nx_vm_raw_live(void* to,int64_t* a){(void)to;(void)a;nx_vm_list* l=(nx_vm_list*)(void*)(intptr_t)a[0];*(bool*)to=(nx_u64)a[2]<(nx_u64)l->n||nx_raw_has(l->p,l->c,a[2]);}
static void nx_vm_raw_filled(void* to,int64_t* a){(void)to;(void)a;nx_vm_list* l=(nx_vm_list*)(void*)(intptr_t)a[0];*(int64_t*)to=l->n;}
static void nx_vm_raw_init(void* to,int64_t* a){(void)to;(void)a;nx_vm_list* l=(nx_vm_list*)(void*)(intptr_t)a[0];if(a[2]!=l->n||a[2]>=l->c||NX_RAW(l->p)->loose)nx_raw_put(0,l->p,&l->n,l->c,(size_t)a[1],a[2]);else l->n++;memcpy((char*)l->p+a[2]*a[1],(void*)(intptr_t)a[3],(size_t)a[1]);}
static void nx_vm_raw_take(void* to,int64_t* a){(void)to;(void)a;nx_vm_list* l=(nx_vm_list*)(void*)(intptr_t)a[0];if(a[2]!=l->n-1||a[2]<0||NX_RAW(l->p)->loose)nx_raw_out(0,l->p,&l->n,l->c,(size_t)a[1],a[2]);else l->n--;memcpy(to,(char*)l->p+a[2]*a[1],(size_t)a[1]);}
static void nx_vm_raw_span(void* to,int64_t* a){(void)to;(void)a;nx_vm_list* l=(nx_vm_list*)(void*)(intptr_t)a[0];if(a[2]<0||a[3]<a[2]||a[3]>l->n)nx_raw_span(0,l->p,l->n,l->c,a[2],a[3]);}
static void nx_vm_raw_spot(void* to,int64_t* a){(void)to;(void)a;nx_vm_list* l=(nx_vm_list*)(void*)(intptr_t)a[0];if((nx_u64)a[2]>=(nx_u64)l->n&&!nx_raw_has(l->p,l->c,a[2]))nx_fail_raw(0,a[2],l->c);*(int64_t*)to=(int64_t)(intptr_t)((char*)l->p+a[2]*a[1]);}
static void nx_vm_raw_source(void* to,int64_t* a){(void)to;(void)a;nx_vm_list* l=(nx_vm_list*)(void*)(intptr_t)a[0];*(int64_t*)to=l->p?NX_RAW(l->p)->source:0;}
static void nx_vm_raw_mark(void* to,int64_t* a){(void)to;(void)a;nx_vm_list* l=(nx_vm_list*)(void*)(intptr_t)a[0];if(l->p)NX_RAW(l->p)->source=a[2];}
static void nx_vm_raw_disown(void* to,int64_t* a){(void)to;(void)a;nx_vm_list* l=(nx_vm_list*)(void*)(intptr_t)a[0];*(int64_t*)to=nx_raw_disown(l->p,l->n,l->c);l->p=0;l->n=l->c=0;}
static void nx_vm_raw_age(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_raw_age(a[2]);}
static void nx_vm_raw_adopt(void* to,int64_t* a){(void)to;(void)a;nx_vm_list* l=(nx_vm_list*)(void*)(intptr_t)a[0];l->p=nx_raw_adopt(0,a[2],a[3],&l->n,&l->c);}
static void nx_vm_raw_look(void* to,int64_t* a){(void)to;(void)a;nx_vm_list* l=(nx_vm_list*)(void*)(intptr_t)a[0];l->p=nx_raw_lend(0,a[2],a[3],0,&l->n,&l->c);}
static void nx_vm_raw_open(void* to,int64_t* a){(void)to;(void)a;nx_vm_list* l=(nx_vm_list*)(void*)(intptr_t)a[0];l->p=nx_raw_lend(0,a[2],a[3],1,&l->n,&l->c);}
static void nx_vm_raw_looked(void* to,int64_t* a){(void)to;(void)a;nx_vm_list* l=(nx_vm_list*)(void*)(intptr_t)a[0];nx_raw_return(a[2],0,l->p,l->n,l->c);l->p=0;l->n=l->c=0;}
static void nx_vm_raw_opened(void* to,int64_t* a){(void)to;(void)a;nx_vm_list* l=(nx_vm_list*)(void*)(intptr_t)a[0];nx_raw_return(a[2],1,l->p,l->n,l->c);l->p=0;l->n=l->c=0;}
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
static void nx_vm_raw_close(void* to,int64_t* a){(void)to;(void)a;nx_vm_list* l=(nx_vm_list*)(void*)(intptr_t)a[0];nx_raw_close(l->p);}
static void nx_vm_raw_has(void* to,int64_t* a){(void)to;(void)a;nx_vm_list* l=(nx_vm_list*)(void*)(intptr_t)a[0];*(bool*)to=l->p&&nx_raw_has(l->p,l->c,a[2]);}
static void nx_vm_raw_loose(void* to,int64_t* a){(void)to;(void)a;nx_vm_list* l=(nx_vm_list*)(void*)(intptr_t)a[0];*(bool*)to=l->p&&NX_RAW(l->p)->loose;}
static void nx_vm_lock(void* to,int64_t* a){(void)to;(void)a;nx_lock((nx_busy*)(intptr_t)a[0],0);}
static void nx_vm_unlock(void* to,int64_t* a){(void)to;(void)a;nx_unlock((nx_busy*)(intptr_t)a[0]);}
static void nx_vm_area_open(void* to,int64_t* a){(void)to;(void)a;*(nx_region*)to=nx_region_open(0,a[0]);}
static void nx_vm_area_close(void* to,int64_t* a){(void)to;(void)a;nx_region r=(nx_region)(intptr_t)a[0];nx_region_close(r);}
static void nx_vm_area_left(void* to,int64_t* a){(void)to;(void)a;nx_region r=(nx_region)(intptr_t)a[0];*(int64_t*)to=(int64_t)nx_region_left(r);}
static void nx_vm_area_room(void* to,int64_t* a){(void)to;(void)a;nx_region r=(nx_region)(intptr_t)a[0];nx_vm_list* l=(nx_vm_list*)(void*)(intptr_t)a[1];*(bool*)to=nx_region_room(r,&l->p,&l->c,l->n,a[2],(size_t)a[3]);}
static void nx_vm_area_full(void* to,int64_t* a){(void)to;(void)a;nx_region r=(nx_region)(intptr_t)a[0];(void)to;nx_fail_region(0,r);}
static void nx_vm_drop_RawFile(void* to,int64_t* a){(void)to;(void)a;nx_res r=*(nx_res*)(intptr_t)a[0];if(r.id)nx_drop_RawFile(r);}
static void nx_vm_drop_RawDir(void* to,int64_t* a){(void)to;(void)a;nx_res r=*(nx_res*)(intptr_t)a[0];if(r.id)nx_drop_RawDir(r);}
static void nx_vm_drop_MockResource(void* to,int64_t* a){(void)to;(void)a;nx_res r=*(nx_res*)(intptr_t)a[0];if(r.id)nx_drop_MockResource(r);}
static void nx_vm_drop_MockBlockingResource(void* to,int64_t* a){(void)to;(void)a;nx_res r=*(nx_res*)(intptr_t)a[0];if(r.id)nx_drop_MockBlockingResource(r);}
static void nx_vm_drop_RawSocket(void* to,int64_t* a){(void)to;(void)a;nx_res r=*(nx_res*)(intptr_t)a[0];if(r.id)nx_drop_RawSocket(r);}
static void nx_vm_drop_RawProcess(void* to,int64_t* a){(void)to;(void)a;nx_res r=*(nx_res*)(intptr_t)a[0];if(r.id)nx_drop_RawProcess(r);}
static void nx_vm_finish(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_app_finish(a[0]);}
static const struct{const char* name;void(*run)(void*,int64_t*);} nx_vm_all[]={
{"arena_tag",nx_vm_arena_tag},
{"cli_arg",nx_vm_cli_arg},
{"app_exit",nx_vm_app_exit},
{"app_exit_status",nx_vm_app_exit_status},
{"console_write",nx_vm_console_write},
{"console_write_bytes",nx_vm_console_write_bytes},
{"console_flush",nx_vm_console_flush},
{"console_find",nx_vm_console_find},
{"console_fill",nx_vm_console_fill},
{"console_take",nx_vm_console_take},
{"console_terminal",nx_vm_console_terminal},
{"console_take_bytes",nx_vm_console_take_bytes},
{"env_get",nx_vm_env_get},
{"env_folder",nx_vm_env_folder},
{"env_program",nx_vm_env_program},
{"fs_kind",nx_vm_fs_kind},
{"fs_make_dir",nx_vm_fs_make_dir},
{"fs_remove",nx_vm_fs_remove},
{"fs_remove_dir",nx_vm_fs_remove_dir},
{"fs_move",nx_vm_fs_move},
{"fs_real",nx_vm_fs_real},
{"fs_time",nx_vm_fs_time},
{"fs_rights",nx_vm_fs_rights},
{"fs_lock",nx_vm_fs_lock},
{"file_open",nx_vm_file_open},
{"file_read",nx_vm_file_read},
{"file_write",nx_vm_file_write},
{"file_finish",nx_vm_file_finish},
{"file_write_text",nx_vm_file_write_text},
{"dir_open",nx_vm_dir_open},
{"dir_next",nx_vm_dir_next},
{"app_interrupt",nx_vm_app_interrupt},
{"task_current",nx_vm_task_current},
{"task_wake",nx_vm_task_wake},
{"task_alarm",nx_vm_task_alarm},
{"task_clock",nx_vm_task_clock},
{"f32_bits",nx_vm_f32_bits},
{"f32_of_bits",nx_vm_f32_of_bits},
{"u64_leading",nx_vm_u64_leading},
{"u64_trailing",nx_vm_u64_trailing},
{"u64_high",nx_vm_u64_high},
{"math_sqrt",nx_vm_math_sqrt},
{"net_find",nx_vm_net_find},
{"net_listen",nx_vm_net_listen},
{"net_open",nx_vm_net_open},
{"net_opened",nx_vm_net_opened},
{"net_accept",nx_vm_net_accept},
{"net_port",nx_vm_net_port},
{"net_receive",nx_vm_net_receive},
{"net_send",nx_vm_net_send},
{"net_send_text",nx_vm_net_send_text},
{"net_shut_write",nx_vm_net_shut_write},
{"net_wait",nx_vm_net_wait},
{"net_any",nx_vm_net_any},
{"net_handle",nx_vm_net_handle},
{"net_watch",nx_vm_net_watch},
{"time_ticks",nx_vm_time_ticks},
{"net_secure",nx_vm_net_secure},
{"net_agree",nx_vm_net_agree},
{"net_identity",nx_vm_net_identity},
{"text_byte_at",nx_vm_text_byte_at},
{"text_room",nx_vm_text_room},
{"text_held",nx_vm_text_held},
{"text_slice",nx_vm_text_slice},
{"f64_bits",nx_vm_f64_bits},
{"f64_of_bits",nx_vm_f64_of_bits},
{"text_word_at",nx_vm_text_word_at},
{"text_byte_len",nx_vm_text_byte_len},
{"text_find_byte",nx_vm_text_find_byte},
{"text_append",nx_vm_text_append},
{"text_to_bytes",nx_vm_text_to_bytes},
{"text_add_bytes",nx_vm_text_add_bytes},
{"bytes_append",nx_vm_bytes_append},
{"app_note",nx_vm_app_note},
{"app_last",nx_vm_app_last},
{"app_detail",nx_vm_app_detail},
{"app_exit_text",nx_vm_app_exit_text},
{"console_write_error",nx_vm_console_write_error},
{"system_windows",nx_vm_system_windows},
{"mock_env",nx_vm_mock_env},
{"mock_next",nx_vm_mock_next},
{"mock_id",nx_vm_mock_id},
{"mock_log",nx_vm_mock_log},
{"process_start",nx_vm_process_start},
{"process_id",nx_vm_process_id},
{"process_wait",nx_vm_process_wait},
{"process_read",nx_vm_process_read},
{"process_stop",nx_vm_process_stop},
{"process_own",nx_vm_process_own},
{"task_hire",nx_vm_task_hire},
{"task_open",nx_vm_task_open},
{"task_close",nx_vm_task_close},
{"task_new",nx_vm_task_new},
{"task_free",nx_vm_task_free},
{"task_next",nx_vm_task_next},
{"task_enter",nx_vm_task_enter},
{"task_state",nx_vm_task_state},
{"task_end",nx_vm_task_end},
{"task_stop",nx_vm_task_stop},
{"task_stopped",nx_vm_task_stopped},
{"task_short",nx_vm_task_short},
{"task_send",nx_vm_task_send},
{"task_settle",nx_vm_task_settle},
{"task_watch",nx_vm_task_watch},
{"test_dir",nx_vm_test_dir},
{"text_is_utf8",nx_vm_text_is_utf8},
{"time_unix_millis",nx_vm_time_unix_millis},
{"time_cpu_ticks",nx_vm_time_cpu_ticks},
{"mock_open",nx_vm_mock_open},
{"mock_blocking_open",nx_vm_mock_blocking_open},
{"task_stopping",nx_vm_task_stopping},
{"mock_inspect",nx_vm_mock_inspect},
{"task_keep",nx_vm_task_keep},
{"task_fetch",nx_vm_task_fetch},
{"raw_reserve",nx_vm_raw_reserve},
{"raw_resize",nx_vm_raw_resize},
{"raw_tryroom",nx_vm_raw_tryroom},
{"raw_release",nx_vm_raw_release},
{"raw_capacity",nx_vm_raw_capacity},
{"raw_live",nx_vm_raw_live},
{"raw_filled",nx_vm_raw_filled},
{"raw_init",nx_vm_raw_init},
{"raw_take",nx_vm_raw_take},
{"raw_span",nx_vm_raw_span},
{"raw_spot",nx_vm_raw_spot},
{"raw_source",nx_vm_raw_source},
{"raw_mark",nx_vm_raw_mark},
{"raw_disown",nx_vm_raw_disown},
{"raw_age",nx_vm_raw_age},
{"raw_adopt",nx_vm_raw_adopt},
{"raw_look",nx_vm_raw_look},
{"raw_open",nx_vm_raw_open},
{"raw_looked",nx_vm_raw_looked},
{"raw_opened",nx_vm_raw_opened},
{"raw_fence",nx_vm_raw_fence},
{"raw_load_I32",nx_vm_raw_load_I32},
{"raw_store_I32",nx_vm_raw_store_I32},
{"raw_cas_I32",nx_vm_raw_cas_I32},
{"raw_add_I32",nx_vm_raw_add_I32},
{"raw_sub_I32",nx_vm_raw_sub_I32},
{"raw_load_I64",nx_vm_raw_load_I64},
{"raw_store_I64",nx_vm_raw_store_I64},
{"raw_cas_I64",nx_vm_raw_cas_I64},
{"raw_add_I64",nx_vm_raw_add_I64},
{"raw_sub_I64",nx_vm_raw_sub_I64},
{"raw_load_U32",nx_vm_raw_load_U32},
{"raw_store_U32",nx_vm_raw_store_U32},
{"raw_cas_U32",nx_vm_raw_cas_U32},
{"raw_add_U32",nx_vm_raw_add_U32},
{"raw_sub_U32",nx_vm_raw_sub_U32},
{"raw_load_U64",nx_vm_raw_load_U64},
{"raw_store_U64",nx_vm_raw_store_U64},
{"raw_cas_U64",nx_vm_raw_cas_U64},
{"raw_add_U64",nx_vm_raw_add_U64},
{"raw_sub_U64",nx_vm_raw_sub_U64},
{"raw_close",nx_vm_raw_close},
{"raw_has",nx_vm_raw_has},
{"raw_loose",nx_vm_raw_loose},
{"lock",nx_vm_lock},
{"unlock",nx_vm_unlock},
{"area_open",nx_vm_area_open},
{"area_close",nx_vm_area_close},
{"area_left",nx_vm_area_left},
{"area_room",nx_vm_area_room},
{"area_full",nx_vm_area_full},
{"drop_RawFile",nx_vm_drop_RawFile},
{"drop_RawDir",nx_vm_drop_RawDir},
{"drop_MockResource",nx_vm_drop_MockResource},
{"drop_MockBlockingResource",nx_vm_drop_MockBlockingResource},
{"drop_RawSocket",nx_vm_drop_RawSocket},
{"drop_RawProcess",nx_vm_drop_RawProcess},
{"finish",nx_vm_finish},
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
/* Lo que el runtime suelta por su cuenta es del intérprete: se le deja apuntado. */
static NX_LOCAL nx_i64s nx_vm_left;
static void nx_vm_late(void* f){if(nx_vm_left.n==nx_vm_left.c)nx_vm_left.p=(nx_i64*)nx_array_grow(nx_vm_left.p,&nx_vm_left.c,8);nx_vm_left.p[nx_vm_left.n++]=(int64_t)(intptr_t)f;}
static int64_t nx_spot_late(void){return (int64_t)(intptr_t)nx_vm_late;}
static void nx_spot_offline(void){nx_vm_offline=1;}
static int64_t nx_spot_left(void){return nx_vm_left.n?nx_vm_left.p[--nx_vm_left.n]:0;}
static int64_t nx_spot_add(int64_t at,int64_t n){return NX_ADD((nx_i64*)(intptr_t)at,n);}
static nx_str nx_spot_said(void){return nx_str_new(nx_vm_msg,(nx_i64)strlen(nx_vm_msg));}
/* Acaba el programa como un fallo de los de un ejecutable. */
static void nx_spot_args(int64_t n){char* z=nx_argv[0];nx_argv+=n;nx_argc-=(int)n;nx_argv[0]=z;}
static void nx_spot_quit(const nx_str* s,int64_t code){char* z=nx_str_cz(s);nx_out_flush();if(code==101)nx_close_all();if(*z)fprintf(stderr,"%s\n",z);fflush(stderr);if(code!=101)code=nx_finish((int)code);fflush(stdout);_Exit((int)code);}
#endif
