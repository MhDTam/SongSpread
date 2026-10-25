#include "SongSpreadAPO.h"
#include <iostream>
#include <ks.h>
#include <ksmedia.h>
#include <strsafe.h>

SongSpreadAPO::SongSpreadAPO() : m_cRef(1), m_pWaveFormat(nullptr) {
    // Attempt to open the IPC Ring Buffer created from the User side (App)
    // Actually, audiodg runs in Session 0, the App runs in Session 1+, so this memory
    // must be opened here. We will attempt OpenOrCreate.
    m_ipc.OpenOrCreate(true); 
}

SongSpreadAPO::~SongSpreadAPO() {
    if (m_pWaveFormat) {
        CoTaskMemFree(m_pWaveFormat);
    }
}

// ---------------------------------------------------------
// IUnknown Core Implementation
// ---------------------------------------------------------
IFACEMETHODIMP SongSpreadAPO::QueryInterface(REFIID iid, void** ppv) {
    if (!ppv) return E_POINTER;
    *ppv = NULL;

    if (iid == IID_IUnknown) {
        *ppv = static_cast<IAudioProcessingObject*>(this);
    } else if (iid == __uuidof(IAudioProcessingObjectRT)) {
        *ppv = static_cast<IAudioProcessingObjectRT*>(this);
    } else if (iid == __uuidof(IAudioProcessingObject)) {
        *ppv = static_cast<IAudioProcessingObject*>(this);
    } else if (iid == __uuidof(IAudioProcessingObjectConfiguration)) {
        *ppv = static_cast<IAudioProcessingObjectConfiguration*>(this);
    } else if (iid == __uuidof(IAudioSystemEffects)) {
        *ppv = static_cast<IAudioSystemEffects*>(this);
    } else if (iid == __uuidof(IAudioSystemEffects2)) {
        *ppv = static_cast<IAudioSystemEffects2*>(this);
    } else {
        return E_NOINTERFACE;
    }

    AddRef();
    return S_OK;
}

IFACEMETHODIMP_(ULONG) SongSpreadAPO::AddRef() {
    return InterlockedIncrement(&m_cRef);
}

IFACEMETHODIMP_(ULONG) SongSpreadAPO::Release() {
    ULONG ulRef = InterlockedDecrement(&m_cRef);
    if (ulRef == 0) delete this;
    return ulRef;
}

// ---------------------------------------------------------
// IAudioProcessingObject
// ---------------------------------------------------------
IFACEMETHODIMP SongSpreadAPO::Reset() {
    return S_OK;
}

IFACEMETHODIMP SongSpreadAPO::GetLatency(HNSTIME* pTime) {
    if (!pTime) return E_POINTER;
    *pTime = 0; // Zero latency APO
    return S_OK;
}

IFACEMETHODIMP SongSpreadAPO::GetRegistrationProperties(APO_REG_PROPERTIES** ppRegProps) {
    if (!ppRegProps) return E_POINTER;
    
    *ppRegProps = (APO_REG_PROPERTIES*)CoTaskMemAlloc(sizeof(APO_REG_PROPERTIES));
    if (!(*ppRegProps)) return E_OUTOFMEMORY;

    ZeroMemory(*ppRegProps, sizeof(APO_REG_PROPERTIES));
    (*ppRegProps)->clsid = CLSID_SongSpreadAPO;
    (*ppRegProps)->Flags = (APO_FLAG)(APO_FLAG_INPLACE | APO_FLAG_SAMPLESPERFRAME_MUST_MATCH | APO_FLAG_FRAMESPERSECOND_MUST_MATCH);
    
    // APO_MAX_FRIENDLY_NAME_LENGTH is 256, APO_MAX_COPYRIGHT_LENGTH is 256
    StringCchCopyW((*ppRegProps)->szFriendlyName, 256, L"SongSpread Zero-Latency APO");
    StringCchCopyW((*ppRegProps)->szCopyrightInfo, 256, L"Copyright (c) 2026 Antigravity");
    
    (*ppRegProps)->u32MajorVersion = 1;
    (*ppRegProps)->u32MinorVersion = 0;
    (*ppRegProps)->u32MinInputConnections = 1;
    (*ppRegProps)->u32MaxInputConnections = 1;
    (*ppRegProps)->u32MinOutputConnections = 1;
    (*ppRegProps)->u32MaxOutputConnections = 1;
    (*ppRegProps)->u32MaxInstances = 0xFFFFFFFF;
    (*ppRegProps)->u32NumAPOInterfaces = 3;
    (*ppRegProps)->iidAPOInterfaceList[0] = __uuidof(IAudioProcessingObjectRT);
    (*ppRegProps)->iidAPOInterfaceList[1] = __uuidof(IAudioSystemEffects);
    (*ppRegProps)->iidAPOInterfaceList[2] = __uuidof(IAudioSystemEffects2);

    return S_OK;
}

IFACEMETHODIMP SongSpreadAPO::Initialize(UINT32 cbDataSize, BYTE* pbyData) {
    return S_OK;
}

IFACEMETHODIMP SongSpreadAPO::IsInputFormatSupported(IAudioMediaType* pOppositeFormat, IAudioMediaType* pRequestedInputFormat, IAudioMediaType** ppSupportedInputFormat) {
    if (!pRequestedInputFormat || !ppSupportedInputFormat) return E_POINTER;
    *ppSupportedInputFormat = NULL;
    return S_OK; // Accept whatever format is requested
}

IFACEMETHODIMP SongSpreadAPO::IsOutputFormatSupported(IAudioMediaType* pOppositeFormat, IAudioMediaType* pRequestedOutputFormat, IAudioMediaType** ppSupportedOutputFormat) {
    if (!pRequestedOutputFormat || !ppSupportedOutputFormat) return E_POINTER;
    *ppSupportedOutputFormat = NULL;
    return S_OK; // Accept whatever format is requested
}

IFACEMETHODIMP SongSpreadAPO::GetInputChannelCount(UINT32* pu32ChannelCount) {
    if (!pu32ChannelCount) return E_POINTER;
    *pu32ChannelCount = 2; // Assume stereo
    return S_OK;
}

// ---------------------------------------------------------
// IAudioProcessingObjectConfiguration
// ---------------------------------------------------------
IFACEMETHODIMP SongSpreadAPO::LockForProcess(
    UINT32 u32NumInputConnections,
    APO_CONNECTION_DESCRIPTOR** ppInputConnections,
    UINT32 u32NumOutputConnections,
    APO_CONNECTION_DESCRIPTOR** ppOutputConnections)
{
    if (u32NumInputConnections == 0 || ppInputConnections == NULL || ppInputConnections[0] == NULL) return E_INVALIDARG;

    // Capture the negotiated format safely via IAudioMediaType
    IAudioMediaType* pMediaType = ppInputConnections[0]->pFormat;
    if (pMediaType) {
        const WAVEFORMATEX* pInFormat = NULL;
        // In the Audio Engine, the pFormat usually points to a structure that can be directly accessed
        // or queried. 
        pInFormat = pMediaType->GetAudioFormat();
        
        if (pInFormat) {
            if (m_pWaveFormat) CoTaskMemFree(m_pWaveFormat);
            
            m_pWaveFormat = (WAVEFORMATEX*)CoTaskMemAlloc(sizeof(WAVEFORMATEXTENSIBLE));
            if (m_pWaveFormat) {
                ZeroMemory(m_pWaveFormat, sizeof(WAVEFORMATEXTENSIBLE));
                size_t copySize = sizeof(WAVEFORMATEX) + pInFormat->cbSize;
                if (copySize > sizeof(WAVEFORMATEXTENSIBLE)) copySize = sizeof(WAVEFORMATEXTENSIBLE);
                memcpy(m_pWaveFormat, pInFormat, copySize);
                
                HANDLE hFile = CreateFileA("C:\\songspread_apo.log", FILE_APPEND_DATA, FILE_SHARE_READ | FILE_SHARE_WRITE, NULL, OPEN_ALWAYS, FILE_ATTRIBUTE_NORMAL, NULL);
                if (hFile != INVALID_HANDLE_VALUE) {
                    char msg[256];
                    sprintf_s(msg, "LockForProcess! FormatTag: 0x%X, Channels: %d, SamplesPerSec: %lu, cbSize: %d\r\n", 
                              m_pWaveFormat->wFormatTag, m_pWaveFormat->nChannels, m_pWaveFormat->nSamplesPerSec, m_pWaveFormat->cbSize);
                    DWORD written; WriteFile(hFile, msg, (DWORD)strlen(msg), &written, NULL); CloseHandle(hFile);
                }
            }
        }
    }
    return S_OK;
}

IFACEMETHODIMP SongSpreadAPO::UnlockForProcess() {
    return S_OK;
}


// ---------------------------------------------------------
// IAudioProcessingObjectRT
// ---------------------------------------------------------
IFACEMETHODIMP_(UINT32) SongSpreadAPO::CalcInputFrames(UINT32 u32OutputFrameCount) {
    return u32OutputFrameCount;
}

IFACEMETHODIMP_(UINT32) SongSpreadAPO::CalcOutputFrames(UINT32 u32InputFrameCount) {
    return u32InputFrameCount;
}

IFACEMETHODIMP_(void) SongSpreadAPO::APOProcess(
    UINT32 u32NumInputConnections,
    APO_CONNECTION_PROPERTY** ppInputConnections,
    UINT32 u32NumOutputConnections,
    APO_CONNECTION_PROPERTY** ppOutputConnections)
{
    UNREFERENCED_PARAMETER(u32NumInputConnections);
    UNREFERENCED_PARAMETER(u32NumOutputConnections);

    APO_CONNECTION_PROPERTY* pInputConn = ppInputConnections[0];
    APO_CONNECTION_PROPERTY* pOutputConn = ppOutputConnections[0];

    UINT32 u32ValidFrames = pInputConn->u32ValidFrameCount;

    // Check if the data is 32-bit float stereo.
    // Windows modern endpoints use WAVEFORMATEXTENSIBLE where wFormatTag == 0xFFFE
    // and the actual format is in the SubFormat GUID.
    bool isFloat32 = false;
    if (m_pWaveFormat) {
        if (m_pWaveFormat->wFormatTag == WAVE_FORMAT_IEEE_FLOAT) {
            isFloat32 = true;
        } else if (m_pWaveFormat->wFormatTag == WAVE_FORMAT_EXTENSIBLE) {
            WAVEFORMATEXTENSIBLE* pExt = reinterpret_cast<WAVEFORMATEXTENSIBLE*>(m_pWaveFormat);
            if (pExt->SubFormat == KSDATAFORMAT_SUBTYPE_IEEE_FLOAT) {
                isFloat32 = true;
            }
        }
    }

    if (!m_pWaveFormat || !isFloat32 || m_pWaveFormat->nChannels != 2) {
        // Unsupported format — pass through unchanged
        if (pInputConn->pBuffer != pOutputConn->pBuffer && m_pWaveFormat) {
            memcpy(reinterpret_cast<void*>(pOutputConn->pBuffer), 
                   reinterpret_cast<void*>(pInputConn->pBuffer), 
                   u32ValidFrames * m_pWaveFormat->nBlockAlign);
        }
        pOutputConn->u32ValidFrameCount = u32ValidFrames;
        pOutputConn->u32BufferFlags = pInputConn->u32BufferFlags;
        return;
    }

    float* pIn = reinterpret_cast<float*>(pInputConn->pBuffer);
    float* pOut = reinterpret_cast<float*>(pOutputConn->pBuffer);

    // If IPC is invalid or not receiving audio data over the IPC...
    bool isAppSending = false;
    SharedMemoryBlock* block = nullptr;
    if (m_ipc.IsValid()) {
        block = m_ipc.Get();
        if (block) {
            isAppSending = block->header.isActive.load(std::memory_order_relaxed);
        }
    }

    if (!isAppSending || !block) {
        // App is silent. Standard pass-through.
        if (pIn != pOut) {
            memcpy(reinterpret_cast<void*>(pOut), reinterpret_cast<void*>(pIn), u32ValidFrames * sizeof(float) * 2);
        }
        pOutputConn->u32ValidFrameCount = u32ValidFrames;
        pOutputConn->u32BufferFlags = pInputConn->u32BufferFlags;
        return;
    }

    // THE MATHEMATICAL INJECTION
    // Read from Ring Buffer
    uint32_t readIdx = block->header.readIndex.load(std::memory_order_relaxed);
    uint32_t writeIdx = block->header.writeIndex.load(std::memory_order_acquire);
    const uint32_t channels = 2;
    const uint32_t capacity = RING_BUFFER_SIZE_FRAMES;

    for (UINT32 f = 0; f < u32ValidFrames; ++f) {
        float ipcSampleL = 0.0f;
        float ipcSampleR = 0.0f;

        // Check if we have unread data from the Flutter app
        if (readIdx != writeIdx) {
            ipcSampleL = block->audioData[readIdx * channels + 0];
            ipcSampleR = block->audioData[readIdx * channels + 1];
            readIdx = (readIdx + 1) % capacity;
        }

        // Add mic sample + clip sample
        float mixedL = pIn[f * channels + 0] + ipcSampleL;
        float mixedR = pIn[f * channels + 1] + ipcSampleR;

        // Hard clamping to prevent distortion
        if (mixedL > 1.0f) mixedL = 1.0f; else if (mixedL < -1.0f) mixedL = -1.0f;
        if (mixedR > 1.0f) mixedR = 1.0f; else if (mixedR < -1.0f) mixedR = -1.0f;

        pOut[f * channels + 0] = mixedL;
        pOut[f * channels + 1] = mixedR;
    }

    // Update read index
    block->header.readIndex.store(readIdx, std::memory_order_release);

    pOutputConn->u32ValidFrameCount = u32ValidFrames;
    // Mark as VALID since we are streaming audio data now, even if the mic was SILENT.
    pOutputConn->u32BufferFlags = BUFFER_VALID; 
}

IFACEMETHODIMP SongSpreadAPO::GetEffectsList(LPGUID *ppEffectsIds, UINT32 *pcEffects, HANDLE Event) {
    if (pcEffects == NULL || ppEffectsIds == NULL) return E_POINTER;
    *ppEffectsIds = NULL;
    *pcEffects = 0;
    return S_OK;
}
