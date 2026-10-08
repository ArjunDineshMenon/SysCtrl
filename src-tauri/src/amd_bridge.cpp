// AMD-only adapter. All entry points are serialized and privilege checked in Rust.
// Driver code is loaded solely from the Windows system directory.
#define NOMINMAX
#include <Windows.h>
#include <cstring>
#include "ADLX.h"
#include "IGPUTuning.h"
#include "IGPUManualGFXTuning.h"
using namespace adlx;
struct Range { int current, minimum, maximum, step, present; };
struct AmdDevice { char identity[512]; char name[256]; Range voltage, graphics; int factory; };
class Runtime {
public:
    HMODULE library = nullptr; IADLXSystem* system = nullptr;
    ADLXTerminate_Fn terminate = nullptr;
    Runtime() {
        wchar_t path[32768]; UINT n = GetSystemDirectoryW(path, 32768);
        if (!n || n > 32700) return;
        wcscat_s(path, L"\\amdadlx64.dll");
        library = LoadLibraryExW(path, nullptr, LOAD_LIBRARY_SEARCH_SYSTEM32 | LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR);
        if (!library) return;
        auto init = reinterpret_cast<ADLXInitialize_Fn>(GetProcAddress(library, ADLX_INIT_FUNCTION_NAME));
        terminate = reinterpret_cast<ADLXTerminate_Fn>(GetProcAddress(library, ADLX_TERMINATE_FUNCTION_NAME));
        if (!init || !terminate || init(ADLX_FULL_VERSION, &system) != ADLX_OK) system = nullptr;
    }
    ~Runtime() { if (system && terminate) terminate(); if (library) FreeLibrary(library); }
};
static bool describe(IADLXGPUTuningServices* service, IADLXGPU* gpu, AmdDevice& out,
                     IADLXManualGraphicsTuning2Ptr& tuning) {
    const char *name = nullptr, *identity = nullptr;
    if (gpu->Name(&name) != ADLX_OK || gpu->PNPString(&identity) != ADLX_OK || !name || !identity ||
        strlen(identity) >= sizeof(out.identity) || strlen(name) >= sizeof(out.name)) return false;
    strcpy_s(out.name, name); strcpy_s(out.identity, identity);
    adlx_bool supported = false, factory = false;
    service->IsAtFactory(gpu, &factory); out.factory = factory ? 1 : 0;
    if (service->IsSupportedManualGFXTuning(gpu, &supported) != ADLX_OK || !supported) return true;
    IADLXInterfacePtr base;
    if (service->GetManualGFXTuning(gpu, &base) != ADLX_OK || !base) return true;
    tuning = IADLXManualGraphicsTuning2Ptr(base);
    if (!tuning) return true;
    ADLX_IntRange bounds{}; int current = 0;
    if (tuning->GetGPUVoltageRange(&bounds) == ADLX_OK && tuning->GetGPUVoltage(&current) == ADLX_OK &&
        bounds.minValue <= bounds.maxValue && bounds.step > 0 && current >= bounds.minValue && current <= bounds.maxValue)
        out.voltage = {current, bounds.minValue, bounds.maxValue, bounds.step, 1};
    if (tuning->GetGPUMaxFrequencyRange(&bounds) == ADLX_OK && tuning->GetGPUMaxFrequency(&current) == ADLX_OK &&
        bounds.minValue > 0 && bounds.minValue <= bounds.maxValue && bounds.step > 0)
        out.graphics = {current, bounds.minValue, bounds.maxValue, bounds.step, 1};
    return true;
}
extern "C" int sysctrl_amd_query(AmdDevice* output, unsigned capacity) {
    if (!output || capacity > 32) return -1;
    Runtime runtime; if (!runtime.system) return -2;
    IADLXGPUTuningServicesPtr service; IADLXGPUListPtr gpus;
    if (runtime.system->GetGPUTuningServices(&service) != ADLX_OK || !service ||
        runtime.system->GetGPUs(&gpus) != ADLX_OK || !gpus) return -3;
    unsigned count = 0;
    for (unsigned i = gpus->Begin(); i < gpus->End() && count < capacity; ++i) {
        IADLXGPUPtr gpu; if (gpus->At(i, &gpu) != ADLX_OK || !gpu) continue;
        AmdDevice out{}; IADLXManualGraphicsTuning2Ptr tuning;
        if (describe(service, gpu, out, tuning)) output[count++] = out;
    }
    return static_cast<int>(count);
}
extern "C" int sysctrl_amd_apply(const char* identity, int kind, int value) {
    if (!identity || strlen(identity) >= 512) return -1;
    Runtime runtime; if (!runtime.system) return -2;
    IADLXGPUTuningServicesPtr service; IADLXGPUListPtr gpus;
    if (runtime.system->GetGPUTuningServices(&service) != ADLX_OK || !service ||
        runtime.system->GetGPUs(&gpus) != ADLX_OK || !gpus) return -3;
    for (unsigned i = gpus->Begin(); i < gpus->End() && i < 32; ++i) {
        IADLXGPUPtr gpu; if (gpus->At(i, &gpu) != ADLX_OK || !gpu) continue;
        AmdDevice out{}; IADLXManualGraphicsTuning2Ptr tuning;
        if (!describe(service, gpu, out, tuning) || strcmp(identity, out.identity)) continue;
        if (kind == 3) return service->ResetToFactory(gpu) == ADLX_OK ? 0 : -6;
        if (!tuning || (kind != 1 && kind != 2)) return -4;
        const Range& bounds = kind == 1 ? out.voltage : out.graphics;
        if (!bounds.present || value < bounds.minimum || value > bounds.maximum ||
            (static_cast<long long>(value) - bounds.minimum) % bounds.step) return -5;
        auto result = kind == 1 ? tuning->SetGPUVoltage(value) : tuning->SetGPUMaxFrequency(value);
        // RESET_NEEDED is deliberately not auto-reset: that would overwrite other settings.
        return result == ADLX_OK ? 0 : -6;
    }
    return -7;
}
