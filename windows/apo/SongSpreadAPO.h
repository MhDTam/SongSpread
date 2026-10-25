#pragma once

#include <initguid.h>
#include <audioenginebaseapo.h>
#include <mmreg.h>
#include <atomic>
#include "ipc_ring_buffer.h"

// Define a unique CLSID for our APO.
// {E4A35ED8-A8A2-4A73-BAC4-B7C95B5B5EE2}
DEFINE_GUID(CLSID_SongSpreadAPO, 
    0xe4a35ed8, 0xa8a2, 0x4a73, 0xba, 0xc4, 0xb7, 0xc9, 0x5b, 0x5b, 0x5e, 0xe2);

class SongSpreadAPO : public IAudioProcessingObject, 
                      public IAudioProcessingObjectRT, 
                      public IAudioProcessingObjectConfiguration,
                      public IAudioSystemEffects2
{
private:
    volatile long m_cRef;
    IpcRingBuffer m_ipc;
    WAVEFORMATEX* m_pWaveFormat; // the format negotiated by the engine natively (usually Float 32, Stereo, 48kHz for modern devices)

public:
    SongSpreadAPO();
    virtual ~SongSpreadAPO();

    // IUnknown
    IFACEMETHODIMP QueryInterface(REFIID iid, void** ppv);
    IFACEMETHODIMP_(ULONG) AddRef();
    IFACEMETHODIMP_(ULONG) Release();

    // IAudioProcessingObject
    IFACEMETHODIMP Reset();
    IFACEMETHODIMP GetLatency(HNSTIME* pTime);
    IFACEMETHODIMP GetRegistrationProperties(APO_REG_PROPERTIES** ppRegProps);
    IFACEMETHODIMP Initialize(UINT32 cbDataSize, BYTE* pbyData);
    IFACEMETHODIMP IsInputFormatSupported(
        IAudioMediaType* pOppositeFormat,
        IAudioMediaType* pRequestedInputFormat,
        IAudioMediaType** ppSupportedInputFormat);
    IFACEMETHODIMP IsOutputFormatSupported(
        IAudioMediaType* pOppositeFormat,
        IAudioMediaType* pRequestedOutputFormat,
        IAudioMediaType** ppSupportedOutputFormat);
    IFACEMETHODIMP GetInputChannelCount(UINT32* pu32ChannelCount);

    // IAudioProcessingObjectRT (Real Time Processing)
    IFACEMETHODIMP_(void) APOProcess(
        UINT32 u32NumInputConnections,
        APO_CONNECTION_PROPERTY** ppInputConnections,
        UINT32 u32NumOutputConnections,
        APO_CONNECTION_PROPERTY** ppOutputConnections);

    IFACEMETHODIMP_(UINT32) CalcInputFrames(UINT32 u32OutputFrameCount);
    IFACEMETHODIMP_(UINT32) CalcOutputFrames(UINT32 u32InputFrameCount);

    // IAudioProcessingObjectConfiguration
    IFACEMETHODIMP LockForProcess(
        UINT32 u32NumInputConnections,
        APO_CONNECTION_DESCRIPTOR** ppInputConnections,
        UINT32 u32NumOutputConnections,
        APO_CONNECTION_DESCRIPTOR** ppOutputConnections);
    
    IFACEMETHODIMP UnlockForProcess();
    
    // IAudioSystemEffects2
    STDMETHOD(GetEffectsList)(LPGUID *ppEffectsIds, UINT32 *pcEffects, HANDLE Event);
};
