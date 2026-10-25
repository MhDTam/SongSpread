#pragma once

#include <windows.h>
#include <sddl.h>
#include <atomic>
#include <cstdint>
#include <string>

// The shared memory size logic:
// We need low latency, so we don't need a huge buffer.
// Let's store 1 second of audio at 48000Hz, 2 channels, 32-bit float.
// 48000 * 2 * 4 bytes = 384,000 bytes.
// Let's use 512KB for the power-of-two mask benefits or just 1MB.
constexpr uint32_t RING_BUFFER_SIZE_FRAMES = 48000; // 1 second
constexpr uint32_t RING_BUFFER_CHANNELS = 2;

// Must be trivially copyable and lock-free
struct SharedAudioHeader {
    std::atomic<uint32_t> writeIndex; // Updated by App
    std::atomic<uint32_t> readIndex;  // Updated by APO
    std::atomic<uint32_t> sampleRate; // Usually 48000
    std::atomic<bool>     isActive;   // Is the app actively sending?
};

struct SharedMemoryBlock {
    SharedAudioHeader header;
    float audioData[RING_BUFFER_SIZE_FRAMES * RING_BUFFER_CHANNELS];
};

class IpcRingBuffer {
private:
    HANDLE m_hMapFile = NULL;
    SharedMemoryBlock* m_pBuf = nullptr;
    bool m_isCreator = false;

public:
    IpcRingBuffer() = default;
    ~IpcRingBuffer() {
        Close();
    }

    bool OpenOrCreate(bool create) {
        // Enforce Global namespace ONLY. 
        // audiodg.exe (Session 0) has SeCreateGlobalPrivilege and will create this.
        // The App (User Session) will only be able to OPEN it, not create it.
        const wchar_t* name = L"Global\\SongSpreadAudioBuffer_v1";

        // Always try to open first
        m_hMapFile = OpenFileMappingW(FILE_MAP_ALL_ACCESS, FALSE, name);
        if (m_hMapFile != NULL) {
            m_isCreator = false;
        } else if (create) {
            // Try creating with permissive security
            SECURITY_ATTRIBUTES sa;
            sa.nLength = sizeof(sa);
            sa.bInheritHandle = FALSE;
            sa.lpSecurityDescriptor = NULL;
            
            // Allow EVERYONE generic read/write
            ConvertStringSecurityDescriptorToSecurityDescriptor(
                L"D:(A;;GA;;;WD)(A;;GA;;;SY)(A;;GA;;;BA)", 
                SDDL_REVISION_1, 
                &sa.lpSecurityDescriptor, 
                NULL);

            m_hMapFile = CreateFileMappingW(
                INVALID_HANDLE_VALUE,
                &sa,
                PAGE_READWRITE,
                0,
                sizeof(SharedMemoryBlock),
                name);

            if (sa.lpSecurityDescriptor) LocalFree(sa.lpSecurityDescriptor);

            if (m_hMapFile != NULL) {
                m_isCreator = (GetLastError() != ERROR_ALREADY_EXISTS);
            }
        }

        if (m_hMapFile == NULL) {
            return false;
        }

        m_pBuf = (SharedMemoryBlock*) MapViewOfFile(m_hMapFile, FILE_MAP_ALL_ACCESS, 0, 0, sizeof(SharedMemoryBlock));

        if (m_pBuf == NULL) {
            CloseHandle(m_hMapFile);
            m_hMapFile = NULL;
            return false;
        }

        // Initialize header if we are the creator
        if (m_isCreator) {
            m_pBuf->header.writeIndex.store(0, std::memory_order_relaxed);
            m_pBuf->header.readIndex.store(0, std::memory_order_relaxed);
            m_pBuf->header.sampleRate.store(48000, std::memory_order_relaxed);
            m_pBuf->header.isActive.store(false, std::memory_order_relaxed);
            memset(m_pBuf->audioData, 0, sizeof(m_pBuf->audioData));
        }

        return true;
    }

    void Close() {
        if (m_pBuf != nullptr) {
            UnmapViewOfFile(m_pBuf);
            m_pBuf = nullptr;
        }
        if (m_hMapFile != NULL) {
            CloseHandle(m_hMapFile);
            m_hMapFile = NULL;
        }
    }

    SharedMemoryBlock* Get() {
        return m_pBuf;
    }

    bool IsValid() const {
        return m_pBuf != nullptr;
    }
};
