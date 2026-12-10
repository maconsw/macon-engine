#!/usr/bin/env bash
cd "$(dirname "$0")"
R=${1:-6}
T=17
./run.sh $R 25 "own T=$T default"              -      --mode own --threads $T
./run.sh $R 25 "own T=$T vulkan"               vulkan --mode own --threads $T
./run.sh $R 25 "own T=$T dx12"                 dx12   --mode own --threads $T
./run.sh $R 25 "own T=$T dx12 WARP"            dx12   --mode own --threads $T --software
./run.sh $R 25 "shared-instance T=$T default"  -      --mode shared-instance --threads $T
./run.sh $R 25 "shared-instance T=$T vulkan"   vulkan --mode shared-instance --threads $T
./run.sh $R 25 "shared-instance T=$T dx12"     dx12   --mode shared-instance --threads $T
./run.sh $R 25 "shared-instance T=$T dx12 WARP" dx12  --mode shared-instance --threads $T --software
./run.sh $R 25 "shared-device T=$T default"    -      --mode shared-device --threads $T
./run.sh $R 25 "shared-device T=$T vulkan"     vulkan --mode shared-device --threads $T
./run.sh $R 25 "shared-device T=$T dx12"       dx12   --mode shared-device --threads $T
./run.sh $R 25 "shared-device T=$T dx12 WARP"  dx12   --mode shared-device --threads $T --software
