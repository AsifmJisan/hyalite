# Third-Party Notices

Hyalite incorporates third-party software and machine learning models.

## Real-ESRGAN ncnn Vulkan

Hyalite bundles the Windows implementation of Real-ESRGAN ncnn Vulkan.

- Project: https://github.com/xinntao/Real-ESRGAN-ncnn-vulkan
- Author: Xintao Wang
- License: MIT
- Original implementation: https://github.com/nihui/realsr-ncnn-vulkan
- Original implementation author: nihui
- Bundled release: v0.2.0
- Release archive: realesrgan-ncnn-vulkan-20220424-windows.zip
- Binary SHA-256: 07E49F7CBB4EDE01AE4DD4C399D3A7E5846E3D2085C3128EFF881E55CB7B1A0C
- Upstream source commit: 37026fE01AE4DD4C399D3A7E5846E3D2085C3128EFF881E55CB7B1A0C

See `LICENSES/Real-ESRGAN-ncnn-vulkan-MIT.txt` for the complete license.

Real-ESRGAN ncnn Vulkan is an ncnn implementation of Real-ESRGAN and builds upon the work of nihui.

### On-demand model files

The following model files are downloaded on demand from the official
Real-ESRGAN v0.2.5.0 Windows release. They are not included in
Hyalite's application package or source repository.

| File | SHA-256 |
|---|---|
| `realesrgan-x4plus.bin` | `713EE713B0353AFAA27976F0563A64A5043BD70B9BD8936C2E26E25EBCDBCDDF` |
| `realesrgan-x4plus.param` | `35330ECECCEA33B6C397A72548E788D5D53BECEE4734C50B7FADA36E89F10A86` |

## Real-ESRGAN

The bundled `realesrgan-x4plus` model weights originate from the official Real-ESRGAN release. No separate model-specific license was identified during this audit. The precise scope of the upstream BSD-3-Clause license over the model weights has not been independently confirmed.

- Project: https://github.com/xinntao/Real-ESRGAN
- Authors: Xintao Wang, Liangbin Xie, Chao Dong, Ying Shan
- License: BSD 3-Clause

See `LICENSES/Real-ESRGAN-BSD-3-Clause.txt` for the upstream license.

Research paper:

*Real-ESRGAN: Training Real-World Blind Super-Resolution with Pure Synthetic Data.*

## Modifications and integration

Hyalite provides its own Rust integration, viewport-based tile processing, progress reporting, and viewer interface.

The upstream AI engine is distributed separately within Hyalite's application package. Hyalite is not the original author of Real-ESRGAN or its underlying models.

All applicable upstream copyright notices and license terms must be preserved.

## glslang

- Project: https://github.com/KhronosGroup/glslang
- Copyright holders include The Khronos Group, Google, 3Dlabs, LunarG, ARM, AMD and other contributors.
- License information: BSD-3-Clause, BSD-2-Clause, MIT, Apache-2.0, and additional component-specific notices.

Hyalite's bundled Real-ESRGAN ncnn Vulkan executable incorporates glslang and SPIR-V components through ncnn.

The compiled glslang components include the GLSL preprocessor, which contains NVIDIA-authored software distributed under NVIDIA's separate license terms.

The generated GLSL parser also contains the GNU Bison parser skeleton, distributed under GPL-3.0 with the special Bison exception.

See `LICENSES/glslang-LICENSE.txt` for the complete upstream license information and applicable notices.

## libwebp

- Project: https://chromium.googlesource.com/webm/libwebp
- Copyright: Google Inc.
- License: BSD 3-Clause
- Version: 1.2.1-31-g8ea81561
- Source revision: 8ea81561d2fdd382da60f57958741a7c23a18eb6

Hyalite bundles libwebp as part of its Real-ESRGAN-ncnn-vulkan
integration. The upstream build uses the bundled libwebp source
with SIMD enabled and optional command-line utilities disabled.

See LICENSES/libwebp-COPYING.txt for the complete license.


## dirent

- Project: https://github.com/tronkko/dirent
- Author: Toni Ronkko
- Copyright: 1998–2019
- License: MIT
- Source revision: 31db6474b5231c180bd4618c8c90e43af50c86d0

The Windows Real-ESRGAN implementation uses the dirent
compatibility header (`win32dirent.h`) for directory traversal.

See LICENSES/dirent-MIT.txt for the complete license.

## Microsoft Visual C++ Runtime

The Real-ESRGAN-ncnn-vulkan Windows executable depends on the Microsoft Visual C++ OpenMP runtime (`vcomp140.dll`).

Hyalite does not redistribute this Microsoft runtime DLL. Users must have a compatible Microsoft Visual C++ Redistributable installed.

Official download and information:
https://learn.microsoft.com/en-us/cpp/windows/latest-supported-vc-redist

The runtime is a Microsoft component and remains subject to Microsoft's licensing terms.

## ncnn

- Project: https://github.com/Tencent/ncnn
- Copyright: Tencent (THL A29 Limited) and other contributors.
- License: BSD 3-Clause, with additional third-party components under their respective licenses.
- Source revision: 6125c9f47cd14b589de0521350668cf9d3d37e3c

Hyalite's bundled Real-ESRGAN-ncnn-vulkan executable incorporates ncnn, including its Vulkan implementation.

The upstream ncnn license file also contains notices and license terms for separately licensed third-party components.

See `LICENSES/ncnn-LICENSE.txt` for the complete license and included third-party notices.
