#!/usr/bin/env bash
# Lượt mở rộng: 15 lần cho cấu hình quyết định. BIN trỏ tới binary đã build.
cd "$(dirname "$0")"
R=${1:-15}
./run.sh $R 25 "own T=17 default"            -      --mode own --threads 17
./run.sh $R 25 "own T=17 vulkan"             vulkan --mode own --threads 17
./run.sh $R 25 "own T=17 dx12"               dx12   --mode own --threads 17
./run.sh $R 25 "shared-instance T=17 default" -     --mode shared-instance --threads 17
./run.sh $R 25 "shared-instance T=17 vulkan" vulkan --mode shared-instance --threads 17
./run.sh $R 25 "shared-device T=17 default"  -      --mode shared-device --threads 17
