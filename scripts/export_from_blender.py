"""
Blender 批处理导出脚本（可选）

用法（Blender 4.2+ / 5.x）：
  blender -b character.blend -P scripts/export_from_blender.py

导出规范见实施方案第 6 节：
- Format: glTF Binary (.glb)
- +Y Up
- Actions 动画，Clip 名：idle / click_happy / remind ...
- 角色正面朝 +Z（Blender 中面向 -Y）
- 脚底原点，高度 0.25–0.5
"""

import bpy
from pathlib import Path

OUT = Path(__file__).resolve().parents[1] / "src-tauri" / "assets" / "pets" / "default" / "pet.glb"
OUT.parent.mkdir(parents=True, exist_ok=True)

# 清理默认相机与灯（若存在）
for obj in list(bpy.data.objects):
    if obj.type in {"CAMERA", "LIGHT"}:
        bpy.data.objects.remove(obj, do_unlink=True)

bpy.ops.export_scene.gltf(
    filepath=str(OUT),
    export_format="GLB",
    use_selection=False,
    export_yup=True,
    export_apply=True,
    export_animations=True,
    export_animation_mode="ACTIONS",
    export_skins=True,
    export_morph=True,
)
print(f"已导出: {OUT}")
