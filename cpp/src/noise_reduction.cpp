#include "noise_reduction.h"
#include <cmath>
#include <vector>
#include <complex>

#ifndef M_PI
#define M_PI 3.14159265358979323846
#endif

class FFT {
public:
    FFT(int size) : n(size), log2n(0) {
        while ((1 << log2n) < n) log2n++;
        n = 1 << log2n;
        initialize();
    }

    ~FFT() = default;

    void forward(std::vector<std::complex<float>>& data) {
        bit_reverse(data);
        transform(data, false);
    }

    void inverse(std::vector<std::complex<float>>& data) {
        bit_reverse(data);
        transform(data, true);
        float scale = 1.0f / n;
        for (auto& x : data) x *= scale;
    }

    int size() const { return n; }

private:
    int n;
    int log2n;
    std::vector<std::complex<float>> twiddle;

    void initialize() {
        twiddle.resize(n / 2);
        for (int i = 0; i < n / 2; i++) {
            float angle = -2.0f * static_cast<float>(M_PI) * i / n;
            twiddle[i] = std::complex<float>(
                std::cos(angle),
                std::sin(angle)
            );
        }
    }

    void bit_reverse(std::vector<std::complex<float>>& data) {
        for (int i = 0, j = 0; i < n; i++) {
            if (j > i) std::swap(data[i], data[j]);
            int k = n;
            while (j & (k >>= 1)) j &= ~k;
            j |= k;
        }
    }

    void transform(std::vector<std::complex<float>>& data, bool inverse) {
        for (int s = 1; s <= log2n; s++) {
            int m = 1 << s;
            int m2 = m >> 1;
            for (int k = 0; k < n; k += m) {
                for (int j = 0; j < m2; j++) {
                    int twiddle_idx = (inverse ? n - j : j) * (n / m) % (n / 2);
                    std::complex<float> w = twiddle[twiddle_idx];
                    if (inverse) w = std::conj(w);
                    
                    std::complex<float> t = w * data[k + j + m2];
                    std::complex<float> u = data[k + j];
                    data[k + j] = u + t;
                    data[k + j + m2] = u - t;
                }
            }
        }
    }
};

class NoiseReducerImpl {
public:
    NoiseReducerImpl(int sample_rate, int frame_size)
        : sample_rate_(sample_rate)
        , frame_size_(frame_size)
        , enabled_(true)
        , strength_(0.8f)
        , fft_(frame_size * 2)
        , noise_estimate_(frame_size, 0.0f)
        , noise_frames_count_(0)
        , overlap_buffer_(frame_size, 0.0f)
    {
        window_.resize(frame_size_);
        for (int i = 0; i < frame_size_; i++) {
            window_[i] = 0.5f * (1.0f - std::cos(2.0f * static_cast<float>(M_PI) * i / (frame_size_ - 1)));
        }
    }

    ~NoiseReducerImpl() = default;

    void set_enabled(bool enabled) { enabled_ = enabled; }
    bool is_enabled() const { return enabled_; }

    void set_strength(float strength) {
        strength_ = std::max(0.0f, std::min(1.0f, strength));
    }
    float get_strength() const { return strength_; }

    void estimate_noise(const float* noise_frame, int samples) {
        int actual_samples = std::min(samples, frame_size_);
        std::vector<std::complex<float>> fft_data(fft_.size(), 0.0f);
        
        for (int i = 0; i < actual_samples; i++) {
            fft_data[i] = noise_frame[i] * window_[i];
        }
        
        fft_.forward(fft_data);
        
        int half_size = frame_size_;
        if (noise_frames_count_ == 0) {
            for (int i = 0; i < half_size; i++) {
                noise_estimate_[i] = std::abs(fft_data[i]);
            }
        } else {
            float alpha = 0.9f;
            for (int i = 0; i < half_size; i++) {
                float mag = std::abs(fft_data[i]);
                noise_estimate_[i] = alpha * noise_estimate_[i] + (1.0f - alpha) * mag;
            }
        }
        noise_frames_count_++;
    }

    void process_float(float* input, float* output, int samples) {
        if (!enabled_ || samples <= 0) {
            if (input != output && samples > 0) {
                std::copy(input, input + samples, output);
            }
            return;
        }

        int actual_samples = std::min(samples, frame_size_);
        
        std::vector<std::complex<float>> fft_data(fft_.size(), 0.0f);
        std::vector<float> phase(frame_size_);
        std::vector<float> magnitude(frame_size_);

        for (int i = 0; i < actual_samples; i++) {
            fft_data[i] = input[i] * window_[i];
        }

        fft_.forward(fft_data);

        for (int i = 0; i < frame_size_; i++) {
            magnitude[i] = std::abs(fft_data[i]);
            phase[i] = std::arg(fft_data[i]);
        }

        std::vector<float> gain(frame_size_, 1.0f);
        float floor = 0.05f + (1.0f - strength_) * 0.9f;
        
        for (int i = 0; i < frame_size_; i++) {
            if (noise_frames_count_ > 0 && noise_estimate_[i] > 0) {
                float snr = magnitude[i] / noise_estimate_[i];
                float target_gain = 1.0f - (noise_estimate_[i] / (magnitude[i] + 1e-6f)) * strength_;
                gain[i] = std::max(floor, target_gain);
            } else {
                gain[i] = floor;
            }
        }

        for (int i = 0; i < frame_size_; i++) {
            float new_mag = magnitude[i] * gain[i];
            fft_data[i] = std::complex<float>(
                new_mag * std::cos(phase[i]),
                new_mag * std::sin(phase[i])
            );
        }

        for (int i = 1; i < frame_size_; i++) {
            fft_data[fft_.size() - i] = std::conj(fft_data[i]);
        }

        fft_.inverse(fft_data);

        for (int i = 0; i < actual_samples; i++) {
            float sample = fft_data[i].real() * window_[i];
            output[i] = sample + overlap_buffer_[i];
            overlap_buffer_[i] = (i + actual_samples < frame_size_) ? 
                fft_data[i + actual_samples].real() * window_[i + actual_samples] : 0.0f;
        }
    }

    void process_int16(const int16_t* input, int16_t* output, int samples) {
        std::vector<float> float_input(samples);
        std::vector<float> float_output(samples);

        for (int i = 0; i < samples; i++) {
            float_input[i] = input[i] / 32768.0f;
        }

        process_float(float_input.data(), float_output.data(), samples);

        for (int i = 0; i < samples; i++) {
            float clamped = std::max(-1.0f, std::min(1.0f, float_output[i]));
            output[i] = static_cast<int16_t>(clamped * 32767.0f);
        }
    }

private:
    int sample_rate_;
    int frame_size_;
    bool enabled_;
    float strength_;
    FFT fft_;
    std::vector<float> window_;
    std::vector<float> noise_estimate_;
    int noise_frames_count_;
    std::vector<float> overlap_buffer_;
};

extern "C" {

NoiseReducer* noise_reducer_create(int sample_rate, int frame_size) {
    return reinterpret_cast<NoiseReducer*>(new NoiseReducerImpl(sample_rate, frame_size));
}

void noise_reducer_destroy(NoiseReducer* reducer) {
    if (reducer) {
        delete reinterpret_cast<NoiseReducerImpl*>(reducer);
    }
}

void noise_reducer_set_enabled(NoiseReducer* reducer, int enabled) {
    if (reducer) {
        reinterpret_cast<NoiseReducerImpl*>(reducer)->set_enabled(enabled != 0);
    }
}

int noise_reducer_is_enabled(NoiseReducer* reducer) {
    if (reducer) {
        return reinterpret_cast<NoiseReducerImpl*>(reducer)->is_enabled() ? 1 : 0;
    }
    return 0;
}

void noise_reducer_set_strength(NoiseReducer* reducer, float strength) {
    if (reducer) {
        reinterpret_cast<NoiseReducerImpl*>(reducer)->set_strength(strength);
    }
}

float noise_reducer_get_strength(NoiseReducer* reducer) {
    if (reducer) {
        return reinterpret_cast<NoiseReducerImpl*>(reducer)->get_strength();
    }
    return 0.8f;
}

void noise_reducer_process_float(NoiseReducer* reducer, float* input, float* output, int samples) {
    if (reducer) {
        reinterpret_cast<NoiseReducerImpl*>(reducer)->process_float(input, output, samples);
    } else if (input != output) {
        std::copy(input, input + samples, output);
    }
}

void noise_reducer_process_int16(NoiseReducer* reducer, const int16_t* input, int16_t* output, int samples) {
    if (reducer) {
        reinterpret_cast<NoiseReducerImpl*>(reducer)->process_int16(input, output, samples);
    } else if (input != output) {
        std::copy(input, input + samples, output);
    }
}

void noise_reducer_estimate_noise(NoiseReducer* reducer, const float* noise_frame, int samples) {
    if (reducer) {
        reinterpret_cast<NoiseReducerImpl*>(reducer)->estimate_noise(noise_frame, samples);
    }
}

}
