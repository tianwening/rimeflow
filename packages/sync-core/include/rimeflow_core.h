#ifndef RIMEFLOW_CORE_H_
#define RIMEFLOW_CORE_H_

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

uint32_t rimeflow_core_abi_version(void);
const char *rimeflow_core_version(void);
uint32_t rimeflow_core_echo_version(char *out, size_t out_len);

#ifdef __cplusplus
}
#endif

#endif
