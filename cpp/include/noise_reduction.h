#ifndef NOISE_REDUCTION_H
#define NOISE_REDUCTION_H

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct NoiseReducer NoiseReducer;

NoiseReducer* noise_reducer_create(int sample_rate, int frame_size);
void noise_reducer_destroy(NoiseReducer* reducer);
void noise_reducer_set_enabled(NoiseReducer* reducer, int enabled);
int noise_reducer_is_enabled(NoiseReducer* reducer);
void noise_reducer_set_strength(NoiseReducer* reducer, float strength);
float noise_reducer_get_strength(NoiseReducer* reducer);
void noise_reducer_process_float(NoiseReducer* reducer, float* input, float* output, int samples);
void noise_reducer_process_int16(NoiseReducer* reducer, const int16_t* input, int16_t* output, int samples);
void noise_reducer_estimate_noise(NoiseReducer* reducer, const float* noise_frame, int samples);

#ifdef __cplusplus
}
#endif

#endif
