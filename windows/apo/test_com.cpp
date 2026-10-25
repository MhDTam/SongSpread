#include <windows.h>
#include <iostream>

int main() {
    CoInitializeEx(NULL, 0);
    IUnknown* pUnk = NULL;
    CLSID clsid;
    CLSIDFromString(L"{E4A35ED8-A8A2-4A73-BAC4-B7C95B5B5EE2}", &clsid);
    HRESULT hr = CoCreateInstance(clsid, NULL, CLSCTX_INPROC_SERVER, IID_IUnknown, (void**)&pUnk);
    if (SUCCEEDED(hr)) {
        std::cout << "COM instantiation SUCCESSFUL!" << std::endl;
        pUnk->Release();
    } else {
        std::cout << "COM instantiation FAILED with HRESULT 0x" << std::hex << hr << std::endl;
    }
    CoUninitialize();
    return 0;
}
