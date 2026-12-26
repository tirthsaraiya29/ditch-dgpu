#include "backends/backends.hpp"

#if defined(DITCH_ENABLE_VULKAN)
#include <vulkan/vulkan.h>
#include <vector>
#endif

namespace ditch::backends {

BackendCapabilities probe_vulkan() noexcept {
    static const BackendCapabilities cached = []() {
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
        VkResult res = vkEnumeratePhysicalDevices(instance, &count, nullptr);
        if ((res != VK_SUCCESS && res != VK_INCOMPLETE) || count == 0) {
            vkDestroyInstance(instance, nullptr);
            caps.available = false;
            caps.notes = res != VK_SUCCESS ? "vkEnumeratePhysicalDevices failed" : "No Vulkan physical devices found";
            return caps;
        }
        std::vector<VkPhysicalDevice> devs(count);
        res = vkEnumeratePhysicalDevices(instance, &count, devs.data());
        if (res != VK_SUCCESS && res != VK_INCOMPLETE) {
            vkDestroyInstance(instance, nullptr);
            caps.available = false;
            caps.notes = "vkEnumeratePhysicalDevices failed";
            return caps;
        }
        devs.resize(count);

        bool picked = false;
        for (VkPhysicalDevice pd : devs) {
            VkPhysicalDeviceProperties props{};
            vkGetPhysicalDeviceProperties(pd, &props);
            if (props.vendorID == 0x10DE) {
                continue; /* Skip NVIDIA PCI vendor per non-NVIDIA backend policy. */
            }
            VkPhysicalDeviceMemoryProperties mem_props{};
            vkGetPhysicalDeviceMemoryProperties(pd, &mem_props);
            uint64_t device_local_max = 0;
            uint64_t total_heap = 0;
            for (uint32_t h = 0; h < mem_props.memoryHeapCount; ++h) {
                const uint64_t sz = static_cast<uint64_t>(mem_props.memoryHeaps[h].size);
                total_heap += sz;
                if ((mem_props.memoryHeaps[h].flags & VK_MEMORY_HEAP_DEVICE_LOCAL_BIT) != 0 && sz > device_local_max) {
                    device_local_max = sz;
                }
            }
            const bool is_igpu = (props.deviceType == VK_PHYSICAL_DEVICE_TYPE_INTEGRATED_GPU);
            caps.device_name = props.deviceName;
            caps.available = true;
            caps.shared_memory = is_igpu;
            caps.reported_memory_bytes = device_local_max > 0 ? device_local_max : total_heap;
            caps.notes = (is_igpu ? "Integrated Vulkan GPU (shared memory)" : "Non-NVIDIA Vulkan GPU") +
                         std::string(" | API ") +
                         std::to_string(VK_API_VERSION_MAJOR(props.apiVersion)) + "." +
                         std::to_string(VK_API_VERSION_MINOR(props.apiVersion)) + "." +
                         std::to_string(VK_API_VERSION_PATCH(props.apiVersion)) +
                         " | probe-only (compute dispatch not yet wired)";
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
    }();
    return cached;
}

} // namespace ditch::backends
