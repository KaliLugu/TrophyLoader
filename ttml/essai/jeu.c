/* Faux TT3.exe pour essai.sh : exporte GameStateManager::Update (même prologue que le vrai) et
 * GameContext::GetUnmodifiedTime, charge dinput8.dll (le modloader), puis simule quelques images. */
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <d3d11.h>
#include <stdio.h>

__declspec(dllexport) volatile int compteur_update;

/* prologue copié de TT3.exe (build 675b5155-1e78000) */
__asm__(
    ".globl \"?Update@GameStateManager@Game@PlayAll@@QEAAXPEAVGameContext@23@@Z\"\n"
    "\"?Update@GameStateManager@Game@PlayAll@@QEAAXPEAVGameContext@23@@Z\":\n"
    "  movq %rbx, 8(%rsp)\n"
    "  movq %rbp, 16(%rsp)\n"
    "  movq %rsi, 24(%rsp)\n"
    "  pushq %rdi\n"
    "  pushq %r14\n"
    "  pushq %r15\n"
    "  subq $0x30, %rsp\n"
    "  incl compteur_update(%rip)\n"
    "  addq $0x30, %rsp\n"
    "  popq %r15\n"
    "  popq %r14\n"
    "  popq %rdi\n"
    "  movq 8(%rsp), %rbx\n"
    "  movq 16(%rsp), %rbp\n"
    "  movq 24(%rsp), %rsi\n"
    "  ret\n");
float temps(void *ctx) __asm__("\"?GetUnmodifiedTime@GameContext@Game@PlayAll@@QEBAMXZ\"");
float temps(void *ctx) { (void)ctx; return 0.016f; }

/* exports aux noms décorés MSVC : écrits à la main, gcc ne sait pas les citer dans .drectve */
__asm__(".section .drectve\n"
        ".ascii \" -export:\\\"?Update@GameStateManager@Game@PlayAll@@QEAAXPEAVGameContext@23@@Z\\\"\"\n"
        ".ascii \" -export:\\\"?GetUnmodifiedTime@GameContext@Game@PlayAll@@QEBAMXZ\\\"\"\n"
        ".text\n");

/* cible des crochets en ligne du mod d'essai */
__declspec(dllexport) __attribute__((noinline)) int cible_essai(int x) {
    volatile int v = x;
    return v + 1;
}

/* vtable pour crochet_vtable */
static int methode(void *self) { (void)self; return 7; }
__declspec(dllexport) void *vtable_essai[2] = {(void *)methode, (void *)methode};

static int present_test(void) {
    WNDCLASSW wc = {0};
    wc.lpfnWndProc = DefWindowProcW;
    wc.lpszClassName = L"jeu";
    RegisterClassW(&wc);
    HWND w = CreateWindowExW(0, L"jeu", L"jeu", WS_OVERLAPPEDWINDOW, 0, 0, 128, 128, 0, 0, 0, 0);
    DXGI_SWAP_CHAIN_DESC sd = {0};
    sd.BufferDesc.Width = 128;
    sd.BufferDesc.Height = 128;
    sd.BufferDesc.Format = DXGI_FORMAT_R8G8B8A8_UNORM;
    sd.SampleDesc.Count = 1;
    sd.BufferUsage = DXGI_USAGE_RENDER_TARGET_OUTPUT;
    sd.BufferCount = 1;
    sd.OutputWindow = w;
    sd.Windowed = TRUE;
    IDXGISwapChain *sc = 0;
    ID3D11Device *dev = 0;
    HRESULT hr = D3D11CreateDeviceAndSwapChain(0, D3D_DRIVER_TYPE_HARDWARE, 0, 0, 0, 0, D3D11_SDK_VERSION, &sd, &sc, &dev, 0, 0);
    if (FAILED(hr)) {
        printf("jeu: pas de D3D11 (%08lx), present non essayé\n", hr);
        return 0;
    }
    for (int i = 0; i < 3; i++) sc->lpVtbl->Present(sc, 0, 0);
    sc->lpVtbl->Release(sc);
    dev->lpVtbl->Release(dev);
    return 3;
}

int main(void) {
    HMODULE m = LoadLibraryW(L"dinput8.dll");
    /* appels par l'adresse exportée, comme le code du vrai jeu (pas d'appel direct inlinable) */
    HMODULE exe = GetModuleHandleW(NULL);
    void (*update)(void *, void *) =
        (void (*)(void *, void *))GetProcAddress(exe, "?Update@GameStateManager@Game@PlayAll@@QEAAXPEAVGameContext@23@@Z");
    int (*cible)(int) = (int (*)(int))GetProcAddress(exe, "cible_essai");
    printf("jeu: dinput8.dll %s, DirectInput8Create %s\n", m ? "chargée" : "ABSENTE",
           m && GetProcAddress(m, "DirectInput8Create") ? "présente" : "ABSENTE");
    for (int i = 0; i < 5; i++) update(0, (void *)1);
    printf("jeu: compteur_update = %d (attendu 5)\n", compteur_update);
    printf("jeu: cible_essai(1) = %d (attendu (1+1)*2+100 = 104)\n", cible(1));
    int (*meth)(void *) = (int (*)(void *))vtable_essai[1];
    printf("jeu: vtable_essai[1]() = %d (attendu 7+1000 = 1007)\n", meth(0));
    printf("jeu: %d Present\n", present_test());
    for (int i = 0; i < 2; i++) update(0, (void *)1);
    return 0;
}
