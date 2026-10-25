#include <windows.h>
#include <iostream>
#include <string>
#include <vector>
#include <mmdeviceapi.h>
#include <initguid.h>
#include <Functiondiscoverykeys_devpkey.h>
#include <strsafe.h>

// Our APO GUID
// {E4A35ED8-A8A2-4A73-BAC4-B7C95B5B5EE2}
const std::wstring APO_CLSID_STR = L"{E4A35ED8-A8A2-4A73-BAC4-B7C95B5B5EE2}";

// Endpoint FX Key (Windows 8.1+)
// {D04E05A6-594B-4FB6-A80D-01AF5EED7D1D}, 7 (PKEY_FX_EndpointEffectClsid)
const PROPERTYKEY PKEY_FX_EndpointEffectClsid = { { 0xD04E05A6, 0x594B, 0x4FB6, { 0xA8, 0x0D, 0x01, 0xAF, 0x5E, 0xED, 0x7D, 0x1D } }, 7 };

void PrintHelp() {
    std::wcout << L"Usage: ApoRegistrator.exe [command] [args]" << std::endl;
    std::wcout << L"Commands:" << std::endl;
    std::wcout << L"  register [path_to_dll] - Registers the COM object system-wide" << std::endl;
    std::wcout << L"  attach [device_id]     - Attaches the APO to the specific endpoint" << std::endl;
    std::wcout << L"  detach [device_id]     - Removes the APO from the specific endpoint" << std::endl;
}

bool RegisterCOM(const std::wstring& dllPath) {
    HKEY hKey;

    // By default, Windows audiodg.exe runs inside a Protected Process sandbox and refuses to load any
    // third-party unsigned DLLs (like ours). We must natively disable this DRM protection flag!
    DWORD dwDisablePPL = 1;
    DWORD existingVal = 0;
    DWORD valType = REG_DWORD;
    DWORD valSize = sizeof(existingVal);
    bool shouldKill = false;

    if (RegCreateKeyExW(HKEY_LOCAL_MACHINE, L"SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Audio", 0, NULL, REG_OPTION_NON_VOLATILE, KEY_READ | KEY_WRITE, NULL, &hKey, NULL) == ERROR_SUCCESS) {
        if (RegQueryValueExW(hKey, L"DisableProtectedAudioDG", NULL, &valType, (LPBYTE)&existingVal, &valSize) != ERROR_SUCCESS || existingVal == 0) {
            RegSetValueExW(hKey, L"DisableProtectedAudioDG", 0, REG_DWORD, (const BYTE*)&dwDisablePPL, sizeof(dwDisablePPL));
            shouldKill = true; // Only gracefully kill Audio Sandbox Context ONCE globally when initially un-sandboxing it
        }
        RegCloseKey(hKey);
    }

    std::wstring subKey = L"CLSID\\" + APO_CLSID_STR;
    
    if (RegCreateKeyExW(HKEY_LOCAL_MACHINE, (L"SOFTWARE\\Classes\\" + subKey).c_str(), 0, NULL, REG_OPTION_NON_VOLATILE, KEY_WRITE, NULL, &hKey, NULL) != ERROR_SUCCESS) {
        std::wcerr << L"Failed to create CLSID key. Are you running as Admin?" << std::endl;
        return false;
    }
    
    LPCWSTR desc = L"SongSpread Zero-Latency APO";
    RegSetValueExW(hKey, NULL, 0, REG_SZ, (const BYTE*)desc, (DWORD)((wcslen(desc) + 1) * sizeof(WCHAR)));
    
    HKEY hInproc;
    if (RegCreateKeyExW(hKey, L"InprocServer32", 0, NULL, REG_OPTION_NON_VOLATILE, KEY_WRITE, NULL, &hInproc, NULL) == ERROR_SUCCESS) {
        RegSetValueExW(hInproc, NULL, 0, REG_SZ, (const BYTE*)dllPath.c_str(), (DWORD)((dllPath.length() + 1) * sizeof(WCHAR)));
        
        LPCWSTR threading = L"Both";
        RegSetValueExW(hInproc, L"ThreadingModel", 0, REG_SZ, (const BYTE*)threading, (DWORD)((wcslen(threading) + 1) * sizeof(WCHAR)));
        RegCloseKey(hInproc);
    }
    RegCloseKey(hKey);

    // Register inside AudioEngine
    std::wstring aeKeyStr = L"SOFTWARE\\Classes\\AudioEngine\\AudioProcessingObjects\\" + APO_CLSID_STR;
    if (RegCreateKeyExW(HKEY_LOCAL_MACHINE, aeKeyStr.c_str(), 0, NULL, REG_OPTION_NON_VOLATILE, KEY_WRITE, NULL, &hKey, NULL) == ERROR_SUCCESS) {
        RegSetValueExW(hKey, L"FriendlyName", 0, REG_SZ, (const BYTE*)desc, (DWORD)((wcslen(desc) + 1) * sizeof(WCHAR)));
        
        DWORD dwFlags = 0xe; // APO_FLAG_SAMPLESPERFRAME_MUST_MATCH(4) | APO_FLAG_FRAMESPERSECOND_MUST_MATCH(8) | APO_FLAG_BITSPERSAMPLE_MUST_MATCH(2)
        RegSetValueExW(hKey, L"Flags", 0, REG_DWORD, (const BYTE*)&dwFlags, sizeof(dwFlags));
        
        DWORD major = 1, minor = 0;
        RegSetValueExW(hKey, L"MajorVersion", 0, REG_DWORD, (const BYTE*)&major, sizeof(major));
        RegSetValueExW(hKey, L"MinorVersion", 0, REG_DWORD, (const BYTE*)&minor, sizeof(minor));

        DWORD connections = 1;
        RegSetValueExW(hKey, L"MinInputConnections", 0, REG_DWORD, (const BYTE*)&connections, sizeof(connections));
        RegSetValueExW(hKey, L"MaxInputConnections", 0, REG_DWORD, (const BYTE*)&connections, sizeof(connections));
        RegSetValueExW(hKey, L"MinOutputConnections", 0, REG_DWORD, (const BYTE*)&connections, sizeof(connections));
        RegSetValueExW(hKey, L"MaxOutputConnections", 0, REG_DWORD, (const BYTE*)&connections, sizeof(connections));

        DWORD instances = 0xFFFFFFFF;
        RegSetValueExW(hKey, L"MaxInstances", 0, REG_DWORD, (const BYTE*)&instances, sizeof(instances));

        DWORD interfaces = 1;
        RegSetValueExW(hKey, L"NumAPOInterfaces", 0, REG_DWORD, (const BYTE*)&interfaces, sizeof(interfaces));
        
        // Use standard IAudioProcessingObjectRT IID as the primary interface (matches common UniteFx style)
        LPCWSTR iidRT = L"{9E1D6A6D-0926-4271-A281-7D28D315A9B8}";
        RegSetValueExW(hKey, L"APOInterface0", 0, REG_SZ, (const BYTE*)iidRT, (DWORD)((wcslen(iidRT) + 1) * sizeof(WCHAR)));
        
        RegCloseKey(hKey);
    }

    std::wcout << L"Successfully registered COM APO." << std::endl;

    if (shouldKill) {
        std::wcout << L"Flushing AudioDG sandbox cache..." << std::endl;
        system("taskkill /f /im audiodg.exe"); 
    }
    
    return true;
}

void LogMsg(const std::wstring& msg) {
    HANDLE hFile = CreateFileA("C:\\Temp\\songspread_registrator_log.txt", FILE_APPEND_DATA, FILE_SHARE_READ, NULL, OPEN_ALWAYS, FILE_ATTRIBUTE_NORMAL, NULL);
    if (hFile != INVALID_HANDLE_VALUE) {
        int size_needed = WideCharToMultiByte(CP_UTF8, 0, msg.c_str(), (int)msg.length(), NULL, 0, NULL, NULL);
        std::string strTo(size_needed, 0);
        WideCharToMultiByte(CP_UTF8, 0, msg.c_str(), (int)msg.length(), &strTo[0], size_needed, NULL, NULL);
        strTo += "\r\n";
        DWORD written;
        WriteFile(hFile, strTo.c_str(), (DWORD)strTo.length(), &written, NULL);
        CloseHandle(hFile);
    }
}

std::wstring ExtractGuid(const std::wstring& endpointId) {
    size_t lastDot = endpointId.find_last_of(L".");
    if (lastDot != std::wstring::npos) {
        return endpointId.substr(lastDot + 1);
    }
    return endpointId;
}

bool AttachOrDetachAPO(const std::wstring& deviceId, bool attach) {
    LogMsg(L"--- AttachOrDetachAPO called for: " + deviceId + (attach ? L" (ATTACH)" : L" (DETACH)"));
    
    HRESULT hr = CoInitializeEx(NULL, COINIT_APARTMENTTHREADED);
    if (FAILED(hr)) return false;

    IMMDeviceEnumerator *pEnumerator = NULL;
    hr = CoCreateInstance(__uuidof(MMDeviceEnumerator), NULL, CLSCTX_ALL, __uuidof(IMMDeviceEnumerator), (void**)&pEnumerator);
    if (FAILED(hr)) {
        LogMsg(L"CoCreateInstance(MMDeviceEnumerator) failed.");
        CoUninitialize();
        return false;
    }

    IMMDevice *pDevice = NULL;
    
    // Strategy 1: Try treating deviceId as an actual endpoint ID
    hr = pEnumerator->GetDevice(deviceId.c_str(), &pDevice);
    
    // Strategy 2: Search by friendly name if ID fails
    if (FAILED(hr)) {
        LogMsg(L"GetDevice by ID failed, trying friendly name search...");
        IMMDeviceCollection *pCollection = NULL;
        hr = pEnumerator->EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE, &pCollection);
        if (SUCCEEDED(hr)) {
            UINT count = 0;
            pCollection->GetCount(&count);
            for (UINT i = 0; i < count; i++) {
                IMMDevice *pCandidate = NULL;
                if (SUCCEEDED(pCollection->Item(i, &pCandidate))) {
                    IPropertyStore *pPropStore = NULL;
                    if (SUCCEEDED(pCandidate->OpenPropertyStore(STGM_READ, &pPropStore))) {
                        PROPVARIANT nameProp;
                        PropVariantInit(&nameProp);
                        if (SUCCEEDED(pPropStore->GetValue(PKEY_Device_FriendlyName, &nameProp)) && nameProp.vt == VT_LPWSTR) {
                            std::wstring friendlyName = nameProp.pwszVal;
                            if (friendlyName.find(deviceId) != std::wstring::npos || deviceId.find(friendlyName) != std::wstring::npos) {
                                pDevice = pCandidate;
                                LogMsg(L"Found device match: " + friendlyName);
                                PropVariantClear(&nameProp);
                                pPropStore->Release();
                                break;
                            }
                        }
                        PropVariantClear(&nameProp);
                        pPropStore->Release();
                    }
                    if (pCandidate && pCandidate != pDevice) pCandidate->Release();
                }
            }
            pCollection->Release();
        }
    }
    pEnumerator->Release();

    if (!pDevice) {
        LogMsg(L"Failed to find device: " + deviceId);
        std::wcerr << L"Failed to find device: " << deviceId << std::endl;
        CoUninitialize();
        return false;
    }

    LPWSTR pRawId = NULL;
    pDevice->GetId(&pRawId);
    std::wstring fullId = pRawId;
    std::wstring actualGuid = ExtractGuid(fullId);
    LogMsg(L"Endpoint Full ID: " + fullId);
    LogMsg(L"Extracted Registry GUID: " + actualGuid);
    CoTaskMemFree(pRawId);
    pDevice->Release();

    // Direct Registry Hardware Hooking
    // FxProperties for Capture devices is under:
    // HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\MMDevices\Audio\Capture\{GUID}\FxProperties
    std::wstring regPath = L"SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\MMDevices\\Audio\\Capture\\" + actualGuid + L"\\FxProperties";
    
    HKEY hKey;
    LSTATUS status = RegOpenKeyExW(HKEY_LOCAL_MACHINE, regPath.c_str(), 0, KEY_SET_VALUE, &hKey);
    if (status != ERROR_SUCCESS) {
        LogMsg(L"Failed to open registry key: " + regPath + L" Error: " + std::to_wstring(status));
        std::wcerr << L"Failed to open registry for endpoint: " << regPath << L". Need Admin rights." << std::endl;
        CoUninitialize();
        return false;
    }

    // SONAR COMPAT HOOK: Register for indices 0, 2, 5, 7
    const std::wstring KEYS[] = {
        L"{d04e05a6-594b-4fb6-a80d-01af5eed7d1d},0", // SFX (Stream Effect)
        L"{d04e05a6-594b-4fb6-a80d-01af5eed7d1d},2", // SFX Alternative (Used by Sonar/Voicemeeter)
        L"{d04e05a6-594b-4fb6-a80d-01af5eed7d1d},5", // MFX (Mode Effect)
        L"{d04e05a6-594b-4fb6-a80d-01af5eed7d1d},7"  // EFX (Endpoint Effect)
    };
    
    for (const auto& keyStr : KEYS) {
        if (attach) {
            status = RegSetValueExW(hKey, keyStr.c_str(), 0, REG_SZ, (const BYTE*)APO_CLSID_STR.c_str(), (DWORD)((APO_CLSID_STR.length() + 1) * sizeof(WCHAR)));
        } else {
            LSTATUS s = RegDeleteValueW(hKey, keyStr.c_str());
            if (s != ERROR_FILE_NOT_FOUND && s != ERROR_SUCCESS) status = s;
        }
    }

    RegCloseKey(hKey);
    CoUninitialize();

    if (status == ERROR_SUCCESS) {
        LogMsg(L"Registry operation successful.");
        std::wcout << (attach ? L"Successfully attached APO." : L"Successfully detached APO.") << std::endl;
        // Kill audiodg to force reload
        system("taskkill /f /im audiodg.exe"); 
        return true;
    } else {
        LogMsg(L"Registry write/delete failed. Error: " + std::to_wstring(status));
        std::wcerr << L"Registry operation failed." << std::endl;
        return false;
    }
}

int wmain(int argc, wchar_t *argv[]) {
    LogMsg(L"=== ApoRegistrator wmain started ===");
    if (argc < 3) {
        PrintHelp();
        return 1;
    }

    std::wstring command = argv[1];
    std::wstring arg = argv[2];

    if (command == L"register") {
        WCHAR pathBuffer[MAX_PATH];
        GetModuleFileNameW(NULL, pathBuffer, MAX_PATH);
        std::wstring exePath(pathBuffer);
        std::wstring dllPath = exePath.substr(0, exePath.find_last_of(L"\\/")) + L"\\" + arg; // arg is like "songspread_apo.dll"

        if (!RegisterCOM(dllPath)) return 1;
    } else if (command == L"attach") {
        // Automatically determine DLL path from our own executable path
        WCHAR pathBuffer[MAX_PATH];
        GetModuleFileNameW(NULL, pathBuffer, MAX_PATH);
        std::wstring exePath(pathBuffer);
        std::wstring dllPath = exePath.substr(0, exePath.find_last_of(L"\\/")) + L"\\songspread_apo.dll";
        
        RegisterCOM(dllPath); // silently register
        if (!AttachOrDetachAPO(arg, true)) return 1;
    } else if (command == L"detach") {
        if (!AttachOrDetachAPO(arg, false)) return 1;
    } else {
        PrintHelp();
        return 1;
    }

    return 0;
}
