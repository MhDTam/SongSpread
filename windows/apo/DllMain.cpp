#include "SongSpreadAPO.h"
#include <new>

// Global DLL reference count
long g_cRefModule = 0;

// COM Class Factory for our APO
class SongSpreadAPOClassFactory : public IClassFactory {
private:
    long m_cRef;
public:
    SongSpreadAPOClassFactory() : m_cRef(1) {
        InterlockedIncrement(&g_cRefModule);
    }
    ~SongSpreadAPOClassFactory() {
        InterlockedDecrement(&g_cRefModule);
    }

    IFACEMETHODIMP QueryInterface(REFIID riid, void **ppv) {
        if (!ppv) return E_POINTER;
        *ppv = NULL;
        if (riid == IID_IUnknown || riid == IID_IClassFactory) {
            *ppv = static_cast<IClassFactory*>(this);
        } else {
            return E_NOINTERFACE;
        }
        AddRef();
        return S_OK;
    }

    IFACEMETHODIMP_(ULONG) AddRef() {
        return InterlockedIncrement(&m_cRef);
    }

    IFACEMETHODIMP_(ULONG) Release() {
        ULONG cRef = InterlockedDecrement(&m_cRef);
        if (cRef == 0) delete this;
        return cRef;
    }

    IFACEMETHODIMP CreateInstance(IUnknown *pUnkOuter, REFIID riid, void **ppv) {
        HANDLE hFile = CreateFileA("C:\\songspread_apo.log", FILE_APPEND_DATA, FILE_SHARE_READ | FILE_SHARE_WRITE, NULL, OPEN_ALWAYS, FILE_ATTRIBUTE_NORMAL, NULL);
        if (hFile != INVALID_HANDLE_VALUE) {
            DWORD written; const char* msg = "CreateInstance called!\r\n";
            WriteFile(hFile, msg, lstrlenA(msg), &written, NULL); CloseHandle(hFile);
        }

        if (!ppv) return E_POINTER;
        *ppv = NULL;
        if (pUnkOuter) return CLASS_E_NOAGGREGATION;

        SongSpreadAPO *pApo = new (std::nothrow) SongSpreadAPO();
        if (!pApo) return E_OUTOFMEMORY;

        HRESULT hr = pApo->QueryInterface(riid, ppv);
        pApo->Release();
        return hr;
    }

    IFACEMETHODIMP LockServer(BOOL fLock) {
        if (fLock) InterlockedIncrement(&g_cRefModule);
        else       InterlockedDecrement(&g_cRefModule);
        return S_OK;
    }
};

STDAPI DllGetClassObject(REFCLSID rclsid, REFIID riid, void **ppv) {
    HANDLE hFile = CreateFileA("C:\\Users\\Public\\songspread_apo.log", FILE_APPEND_DATA, FILE_SHARE_READ, NULL, OPEN_ALWAYS, FILE_ATTRIBUTE_NORMAL, NULL);
    if (hFile != INVALID_HANDLE_VALUE) {
        char msg[512];
        sprintf_s(msg, "DllGetClassObject vAPR15_V2! Requesting CLSID: {%08lX-%04hX-%04hX-%02X%02X-%02X%02X%02X%02X%02X%02X}, IID: {%08lX-%04hX-%04hX-%02X%02X-%02X%02X%02X%02X%02X%02X}\r\n", 
                  rclsid.Data1, rclsid.Data2, rclsid.Data3, rclsid.Data4[0], rclsid.Data4[1], rclsid.Data4[2], rclsid.Data4[3], rclsid.Data4[4], rclsid.Data4[5], rclsid.Data4[6], rclsid.Data4[7],
                  riid.Data1, riid.Data2, riid.Data3, riid.Data4[0], riid.Data4[1], riid.Data4[2], riid.Data4[3], riid.Data4[4], riid.Data4[5], riid.Data4[6], riid.Data4[7]);
        DWORD written; WriteFile(hFile, msg, (DWORD)strlen(msg), &written, NULL); CloseHandle(hFile);
    }

    if (!ppv) return E_POINTER;
    *ppv = NULL;

    if (rclsid == CLSID_SongSpreadAPO) {
        SongSpreadAPOClassFactory *pFactory = new (std::nothrow) SongSpreadAPOClassFactory();
        if (!pFactory) return E_OUTOFMEMORY;
        
        if (hFile != INVALID_HANDLE_VALUE) {
            hFile = CreateFileA("C:\\Users\\Public\\songspread_apo.log", FILE_APPEND_DATA, FILE_SHARE_READ, NULL, OPEN_ALWAYS, FILE_ATTRIBUTE_NORMAL, NULL);
            const char* msg2 = "Creating ClassFactory and Querying interface...\r\n";
            DWORD written; WriteFile(hFile, msg2, (DWORD)strlen(msg2), &written, NULL); CloseHandle(hFile);
        }

        HRESULT hr = pFactory->QueryInterface(riid, ppv);
        pFactory->Release();
        return hr;
    }
    return CLASS_E_CLASSNOTAVAILABLE;
}

STDAPI DllCanUnloadNow() {
    return (g_cRefModule == 0) ? S_OK : S_FALSE;
}

BOOL APIENTRY DllMain(HMODULE hModule, DWORD ul_reason_for_call, LPVOID lpReserved) {
    if (ul_reason_for_call == DLL_PROCESS_ATTACH) {
        DisableThreadLibraryCalls(hModule);
        
        HANDLE hFile = CreateFileA("C:\\songspread_apo.log", FILE_APPEND_DATA, FILE_SHARE_READ | FILE_SHARE_WRITE, NULL, OPEN_ALWAYS, FILE_ATTRIBUTE_NORMAL, NULL);
        if (hFile != INVALID_HANDLE_VALUE) {
            DWORD written;
            const char* msg = "--- DllMain ATTACH vAPR15_V3_DIAGNOSTIC --- Process ID: ";
            WriteFile(hFile, msg, (DWORD)strlen(msg), &written, NULL);
            char pid[32]; sprintf_s(pid, "%lu\r\n", GetCurrentProcessId());
            WriteFile(hFile, pid, (DWORD)strlen(pid), &written, NULL);
            CloseHandle(hFile);
        }
    }
    return TRUE;
}
