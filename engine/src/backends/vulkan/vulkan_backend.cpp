#include "backends/backends.hpp"

#if defined(DITCH_ENABLE_VULKAN)
#include <vulkan/vulkan.h>
#include <vector>
#endif

namespace ditch::backends {

BackendCapabilities probe_vulkan() noexcept {
    BackendCapabilities caps;
    caps.kind = DITCH_BACKEND_VULKAN;
    caps.shared_memory = true;
#if defined(DITCH_ENABLE_VULKAN)
    VkApplicationInfo app{};
    app.sType = VK_STRUCTURE_TYPE_APPLICATION_INFO;
    app.pApplicationName = "ditch-engine";
    app.apiVersion = VK_API_VERSION_1_2;

    VkInstanceCreateInfo ci{};
    ci.sType = VK_STRUCTURE_TYPE_INSTANCE_CREATE_INFO;
    ci.pApplicationInfo = &app;

    VkInstance instance = VK_NULL_HANDLE;
    if (vkCreateInstance(&ci, nullptr, &instance) != VK_SUCCESS) {
        caps.available = false;
        caps.notes = "Vulkan instance creation failed; falling back to CPU";
        return caps;
    }

    uint32_t count = 0;
    vkEnumeratePhysicalDevices(instance, &count, nullptr);
    if (count == 0) {
        vkDestroyInstance(instance, nullptr);
        caps.available = false;
        caps.notes = "No Vulkan physical devices found";
        return caps;
    }
    std::vector<VkPhysicalDevice> devs(count);
    vkEnumeratePhysicalDevices(instance, &count, devs.data());

    // Prefer integrated non-NVIDIA GPU for thin-laptop scope.
    bool picked = false;
    for (VkPhysicalDevice pd : devs) {
        VkPhysicalDeviceProperties props{};
        vkGetPhysicalDeviceProperties(pd, &props);
        if (props.vendorID == 0x10DE) {
            continue; /* Skip NVIDIA PCI vendor per non-NVIDIA backend policy. */
        }
        caps.device_name = props.deviceName;
        caps.available = true;
        caps.shared_memory = (props.deviceType == VK_PHYSICAL_DEVICE_TYPE_INTEGRATED_GPU);
        caps.notes = caps.shared_memory ? "Integrated Vulkan GPU (shared memory)" : "Non-NVIDIA Vulkan GPU";
        picked = true;
        if (caps.shared_memory) break;
    }
    if (!picked) {
        caps.available = false;
        caps.notes = "No eligible non-NVIDIA Vulkan device found";
    }
    vkDestroyInstance(instance, nullptr);
#else
    caps.available = false;
    caps.notes = "Built without DITCH_VULKAN";
#endif
    return caps;
}

} // namespace ditch::backends
