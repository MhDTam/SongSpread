#pragma once

/*
 * mix_ring_buffer.h — Lock-free Single-Producer Single-Consumer ring buffer
 * for passing mixed clip audio from the playback engine to the mic engine's
 * VC duplex callback, all within the same process.
 *
 * Producer: playback_engine.cpp  (playback_on_process callback)
 * Consumer: mic_engine.cpp       (vc_data_callback)
 *
 * Both run on audio threads in the same DLL — no IPC needed.
 */

#include <atomic>
#include <cstdint>
#include <cstring>
#include <algorithm>

// 1 second at 48kHz stereo
static constexpr uint32_t MIX_RING_CAPACITY = 48000;
static constexpr uint32_t MIX_RING_CHANNELS = 2;

class MixRingBuffer {
public:
    MixRingBuffer() {
        m_writeIdx.store(0, std::memory_order_relaxed);
        m_readIdx.store(0, std::memory_order_relaxed);
        memset(m_data, 0, sizeof(m_data));
    }

    /// Producer: write interleaved stereo float frames.
    /// Called from playback engine's onProcess hook.
    void write(const float* frames, uint32_t frameCount) {
        uint32_t wr = m_writeIdx.load(std::memory_order_relaxed);

        for (uint32_t f = 0; f < frameCount; ++f) {
            m_data[wr * MIX_RING_CHANNELS + 0] = frames[f * MIX_RING_CHANNELS + 0];
            m_data[wr * MIX_RING_CHANNELS + 1] = frames[f * MIX_RING_CHANNELS + 1];
            wr = (wr + 1) % MIX_RING_CAPACITY;
        }

        m_writeIdx.store(wr, std::memory_order_release);
    }

    /// Consumer: read and ADD interleaved stereo float frames into output buffer.
    /// Called from mic engine's vc_data_callback.
    /// Returns the number of frames actually mixed.
    uint32_t readAndMix(float* output, uint32_t frameCount, uint32_t outChannels, float gain) {
        uint32_t rd = m_readIdx.load(std::memory_order_relaxed);
        uint32_t wr = m_writeIdx.load(std::memory_order_acquire);

        uint32_t available = (wr >= rd) ? (wr - rd) : (MIX_RING_CAPACITY - rd + wr);
        uint32_t toRead = (frameCount < available) ? frameCount : available;

        for (uint32_t f = 0; f < toRead; ++f) {
            float sampleL = m_data[rd * MIX_RING_CHANNELS + 0] * gain;
            float sampleR = m_data[rd * MIX_RING_CHANNELS + 1] * gain;
            rd = (rd + 1) % MIX_RING_CAPACITY;

            // Add (mix) clip audio into the output buffer
            if (outChannels >= 2) {
                output[f * outChannels + 0] += sampleL;
                output[f * outChannels + 1] += sampleR;
            } else if (outChannels == 1) {
                output[f] += (sampleL + sampleR) * 0.5f; // Downmix to mono
            }

            // Clamp to prevent distortion
            for (uint32_t c = 0; c < outChannels; ++c) {
                float& s = output[f * outChannels + c];
                if (s > 1.0f) s = 1.0f;
                else if (s < -1.0f) s = -1.0f;
            }
        }

    m_readIdx.store(rd, std::memory_order_release);
        return toRead;
    }

    /// Consumer: read interleaved stereo float frames.
    /// Returns the number of frames actually read.
    uint32_t read(float* output, uint32_t frameCount) {
        uint32_t rd = m_readIdx.load(std::memory_order_relaxed);
        uint32_t wr = m_writeIdx.load(std::memory_order_acquire);

        uint32_t available = (wr >= rd) ? (wr - rd) : (MIX_RING_CAPACITY - rd + wr);
        uint32_t toRead = (frameCount < available) ? frameCount : available;

        for (uint32_t f = 0; f < toRead; f++) {
            output[f * MIX_RING_CHANNELS + 0] = m_data[rd * MIX_RING_CHANNELS + 0];
            output[f * MIX_RING_CHANNELS + 1] = m_data[rd * MIX_RING_CHANNELS + 1];
            rd = (rd + 1) % MIX_RING_CAPACITY;
        }

        m_readIdx.store(rd, std::memory_order_release);
        return toRead;
    }

    /// Check how many frames are available to read
    uint32_t available() const {
        uint32_t rd = m_readIdx.load(std::memory_order_relaxed);
        uint32_t wr = m_writeIdx.load(std::memory_order_acquire);
        return (wr >= rd) ? (wr - rd) : (MIX_RING_CAPACITY - rd + wr);
    }

    /// Reset the buffer
    void reset() {
        m_writeIdx.store(0, std::memory_order_relaxed);
        m_readIdx.store(0, std::memory_order_relaxed);
    }

private:
    float m_data[MIX_RING_CAPACITY * MIX_RING_CHANNELS];
    std::atomic<uint32_t> m_writeIdx;
    std::atomic<uint32_t> m_readIdx;
};
