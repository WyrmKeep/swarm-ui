import json
import math
import sys
from pathlib import Path

import bmesh
import bpy
from mathutils import Euler, Vector

HERE = Path(__file__).resolve().parent
OUT = HERE.parent / "assets" / "robot"
PALETTE = json.loads((HERE / "palette.json").read_text())

SIDE = 216
SAMPLES = 128
QUALITY = 92
VIEW_HEIGHT = 2.62
VIEW_CENTER_Z = 1.02
CAMERA_DISTANCE = 12.0
SENSOR_MM = 24.0
CAMERA_TURN = math.radians(-11.0)
CAMERA_LIFT = math.radians(6.0)

HEAD_SIZE = (1.16, 0.94, 0.9)
HEAD_ROUND = 0.3
HEAD_Z = 1.34
NECK_Z = 0.84
NECK_RADIUS = 0.14
NECK_HEIGHT = 0.16
VISOR_SIZE = (0.88, 0.12, 0.5)
VISOR_ROUND = 0.045
VISOR_Y = -0.45
VISOR_Z = 0.02
EAR_SIZE = (0.12, 0.3, 0.3)
EAR_ROUND = 0.055
EAR_SINK = 0.02
BODY_SIZE = (0.72, 0.6, 0.58)
BODY_ROUND = 0.24
BODY_Z = 0.5
ARM_SIZE = (0.2, 0.2, 0.6)
ARM_ROUND = 0.095
ARM_RISE = 0.06
SHOULDER = (0.42, 0.0, 0.72)
JOINT_RADIUS = 0.12
HAND_RADIUS = 0.13
HAND_RISE = 0.02
FOOT_SIZE = (0.26, 0.34, 0.24)
FOOT_ROUND = 0.09
FOOT_X = 0.2
FOOT_Y = -0.03
FOOT_Z = 0.12
STALK_RADIUS = 0.028
STALK_HEIGHT = 0.26
STALK_SINK = 0.02
TIP_RADIUS = 0.085
TIP_SEAT = 0.6
CHEST_SIZE = (0.2, 0.09, 0.075)
CHEST_ROUND = 0.03
CHEST_Y = -0.285
CHEST_Z = 0.56
EYE_DEPTH = 0.05
EYE_Y = -0.5
EYE_X = 0.215
EYE_Z = 0.03
EYE_RADIUS = 0.125
EYE_SMALL = 0.8
EYE_WIDE = 1.2
EYE_ODD = (0.7, 1.12)
EYE_STACK = 0.004
ARC_RADIUS = 1.25
ARC_DROP = 0.55
HAPPY_THICK = 0.5
HAPPY_OPEN = 0.22
SHUT_THICK = 0.5
SHUT_OPEN = 0.5
BAR_HALF = (0.14, 0.036)
ROUND_STEPS = 5
SQUIRCLE = 0.62
RING = 24
WELD = 0.00001

SHELL_ROUGH = 0.42
SHELL_COAT = 0.35
TRIM_ROUGH = 0.5
VISOR_ROUGH = 0.38
VISOR_COAT = 0.25
LENS_ROUGH = 0.2
LENS_COAT = 1.0
SRGB_KNEE = 0.04045
SRGB_SLOPE = 12.92
SRGB_OFFSET = 0.055
SRGB_GAMMA = 2.4

KEY_WATTS = 520.0
FILL_WATTS = 150.0
RIM_WATTS = 320.0
KEY_AT = (-3.2, -4.2, 5.2)
FILL_AT = (3.6, -3.4, 1.6)
RIM_AT = (1.6, 4.0, 3.6)
LIGHT_SIZE = 3.4
WORLD_GREY = 0.035


def rgb(hex_colour):
    value = hex_colour.lstrip("#")
    srgb = [int(value[at : at + 2], 16) / 255.0 for at in (0, 2, 4)]
    return [
        channel / SRGB_SLOPE
        if channel <= SRGB_KNEE
        else ((channel + SRGB_OFFSET) / (1.0 + SRGB_OFFSET)) ** SRGB_GAMMA
        for channel in srgb
    ]


def surface(name, hex_colour, roughness, coat=0.0):
    material = bpy.data.materials.new(name)
    shader = next(node for node in material.node_tree.nodes if node.type == "BSDF_PRINCIPLED")
    shader.inputs["Base Color"].default_value = (*rgb(hex_colour), 1.0)
    shader.inputs["Roughness"].default_value = roughness
    shader.inputs["Coat Weight"].default_value = coat
    return material


def glow(name):
    material = bpy.data.materials.new(name)
    tree = material.node_tree
    for node in list(tree.nodes):
        if node.type != "OUTPUT_MATERIAL":
            tree.nodes.remove(node)
    output = next(node for node in tree.nodes if node.type == "OUTPUT_MATERIAL")
    emission = tree.nodes.new("ShaderNodeEmission")
    emission.inputs["Color"].default_value = (1.0, 1.0, 1.0, 1.0)
    emission.inputs["Strength"].default_value = 1.0
    tree.links.new(emission.outputs["Emission"], output.inputs["Surface"])
    return material


def finish(name, bm, material, parent, at, smooth=True):
    bmesh.ops.remove_doubles(bm, verts=bm.verts[:], dist=WELD)
    bmesh.ops.dissolve_degenerate(bm, edges=bm.edges[:], dist=WELD)
    for face in bm.faces:
        face.smooth = smooth
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces[:])
    mesh = bpy.data.meshes.new(name)
    bm.to_mesh(mesh)
    bm.free()
    mesh.materials.append(material)
    piece = bpy.data.objects.new(name, mesh)
    bpy.context.scene.collection.objects.link(piece)
    piece.parent = parent
    piece.location = at
    return piece


def pebble(name, size, radius, material, parent, at):
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=1.0)
    bmesh.ops.scale(bm, vec=Vector(size), verts=bm.verts[:])
    bmesh.ops.bevel(
        bm,
        geom=bm.edges[:],
        offset=radius,
        segments=ROUND_STEPS,
        profile=SQUIRCLE,
        affect="EDGES",
        clamp_overlap=True,
    )
    return finish(name, bm, material, parent, at)


def ball(name, radius, material, parent, at):
    bm = bmesh.new()
    bmesh.ops.create_uvsphere(bm, u_segments=RING, v_segments=RING // 2, radius=radius)
    return finish(name, bm, material, parent, at)


def rod(name, radius, height, material, parent, at):
    bm = bmesh.new()
    bmesh.ops.create_cone(
        bm, cap_ends=True, segments=RING, radius1=radius, radius2=radius, depth=height
    )
    bmesh.ops.translate(bm, vec=Vector((0.0, 0.0, height / 2.0)), verts=bm.verts[:])
    return finish(name, bm, material, parent, at)


def slab(name, outline, material, parent, at):
    bm = bmesh.new()
    front = [bm.verts.new((x, -EYE_DEPTH / 2.0, z)) for x, z in outline]
    back = [bm.verts.new((x, EYE_DEPTH / 2.0, z)) for x, z in outline]
    bm.faces.new(front)
    bm.faces.new(list(reversed(back)))
    count = len(outline)
    for here in range(count):
        following = (here + 1) % count
        bm.faces.new([front[following], front[here], back[here], back[following]])
    return finish(name, bm, material, parent, at, smooth=False)


def disc(radius):
    return [
        (radius * math.cos(turn), radius * math.sin(turn))
        for turn in (step * math.tau / RING for step in range(RING))
    ]


def bar(half_width, half_height, lean):
    points = []
    for side, start in ((1.0, -math.pi / 2.0), (-1.0, math.pi / 2.0)):
        for step in range(RING // 2 + 1):
            turn = start + step * math.pi / (RING // 2)
            points.append(
                (
                    side * (half_width - half_height) + half_height * math.cos(turn),
                    half_height * math.sin(turn),
                )
            )
    cos, sin = math.cos(lean), math.sin(lean)
    return [(x * cos - z * sin, x * sin + z * cos) for x, z in points]


def arc(radius, thickness, opening, flip):
    sweep = math.pi - 2.0 * opening
    outer = [
        (radius * math.cos(turn), radius * math.sin(turn))
        for turn in (opening + step * sweep / RING for step in range(RING + 1))
    ]
    inner = [
        ((radius - thickness) * math.cos(turn), (radius - thickness) * math.sin(turn))
        for turn in (math.pi - opening - step * sweep / RING for step in range(RING + 1))
    ]
    points = outer + inner
    lift = -radius * ARC_DROP
    if flip:
        return [(x, -(z + lift)) for x, z in reversed(points)]
    return [(x, z + lift) for x, z in points]


EYES = {
    "round": lambda side: [disc(EYE_RADIUS)],
    "small": lambda side: [disc(EYE_RADIUS * EYE_SMALL)],
    "wide": lambda side: [disc(EYE_RADIUS * EYE_WIDE)],
    "odd": lambda side: [disc(EYE_RADIUS * EYE_ODD[side > 0])],
    "happy": lambda side: [
        arc(EYE_RADIUS * ARC_RADIUS, EYE_RADIUS * HAPPY_THICK, HAPPY_OPEN, flip=False)
    ],
    "shut": lambda side: [
        arc(EYE_RADIUS * ARC_RADIUS, EYE_RADIUS * SHUT_THICK, SHUT_OPEN, flip=True)
    ],
    "cross": lambda side: [
        bar(*BAR_HALF, lean=math.pi / 4.0),
        bar(*BAR_HALF, lean=-math.pi / 4.0),
    ],
}

POSES = {
    "asleep": {
        "eyes": "shut",
        "gaze": (0.0, -0.04),
        "head": (13.0, 0.0, 5.0),
        "body": (4.0, 0.0, 0.0),
        "left": (6.0, 5.0),
        "right": (6.0, 5.0),
        "stalk": 26.0,
        "lift": 0.0,
    },
    "thinking": {
        "eyes": "small",
        "gaze": (0.06, 0.09),
        "head": (-6.0, 0.0, -9.0),
        "body": (0.0, 0.0, 0.0),
        "left": (4.0, 6.0),
        "right": (-130.0, 58.0),
        "stalk": -10.0,
        "lift": 0.0,
    },
    "waving": {
        "eyes": "wide",
        "gaze": (0.0, 0.0),
        "head": (-2.0, 0.0, 6.0),
        "body": (0.0, 0.0, 0.0),
        "left": (4.0, 8.0),
        "right": (-8.0, 152.0),
        "stalk": 0.0,
        "lift": 0.0,
    },
    "working": {
        "eyes": "round",
        "gaze": (0.0, -0.06),
        "head": (10.0, 0.0, 0.0),
        "body": (6.0, 0.0, 0.0),
        "left": (-68.0, 10.0),
        "right": (-68.0, 10.0),
        "stalk": 8.0,
        "lift": 0.0,
    },
    "shrugging": {
        "eyes": "odd",
        "gaze": (0.0, 0.0),
        "head": (0.0, 12.0, 0.0),
        "body": (0.0, 0.0, 0.0),
        "left": (-14.0, 72.0),
        "right": (-14.0, 72.0),
        "stalk": -20.0,
        "lift": 0.0,
    },
    "alarmed": {
        "eyes": "cross",
        "gaze": (0.0, 0.0),
        "head": (-5.0, 0.0, 0.0),
        "body": (-8.0, 0.0, 0.0),
        "left": (-55.0, 150.0),
        "right": (-55.0, 150.0),
        "stalk": 0.0,
        "lift": 0.0,
    },
    "cheering": {
        "eyes": "happy",
        "gaze": (0.0, 0.01),
        "head": (-8.0, 0.0, -4.0),
        "body": (-2.0, 0.0, 0.0),
        "left": (-6.0, 122.0),
        "right": (-6.0, 122.0),
        "stalk": 0.0,
        "lift": 0.07,
    },
}
REST = "waving"


def scene_setup():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.unit_settings.system = "METRIC"
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples = SAMPLES
    scene.cycles.use_denoising = True
    scene.cycles.seed = 0
    scene.render.resolution_x = SIDE
    scene.render.resolution_y = SIDE
    scene.render.resolution_percentage = 100
    scene.render.film_transparent = True
    scene.render.image_settings.media_type = "IMAGE"
    scene.render.image_settings.file_format = "WEBP"
    scene.render.image_settings.color_mode = "RGBA"
    scene.render.image_settings.quality = QUALITY
    world = bpy.data.worlds.new("Room")
    background = next(node for node in world.node_tree.nodes if node.type == "BACKGROUND")
    background.inputs["Color"].default_value = (WORLD_GREY, WORLD_GREY, WORLD_GREY, 1.0)
    scene.world = world
    return scene


def aim(piece, target):
    piece.rotation_euler = (
        (Vector(target) - piece.location).to_track_quat("-Z", "Y").to_euler()
    )


def lamp(name, watts, at, target):
    data = bpy.data.lights.new(name, "AREA")
    data.energy = watts
    data.size = LIGHT_SIZE
    light = bpy.data.objects.new(name, data)
    bpy.context.scene.collection.objects.link(light)
    light.location = at
    aim(light, target)
    return light


def stage(scene):
    target = (0.0, 0.0, VIEW_CENTER_Z)
    lamps = [
        lamp("Key", KEY_WATTS, KEY_AT, target),
        lamp("Fill", FILL_WATTS, FILL_AT, target),
        lamp("Rim", RIM_WATTS, RIM_AT, target),
    ]
    data = bpy.data.cameras.new("Lens")
    data.sensor_fit = "VERTICAL"
    data.sensor_height = SENSOR_MM
    data.lens = CAMERA_DISTANCE * SENSOR_MM / VIEW_HEIGHT
    camera = bpy.data.objects.new("Lens", data)
    scene.collection.objects.link(camera)
    reach = Vector((0.0, -CAMERA_DISTANCE, 0.0))
    reach.rotate(Euler((-CAMERA_LIFT, 0.0, CAMERA_TURN)))
    camera.location = Vector(target) + reach
    aim(camera, target)
    scene.camera = camera
    return lamps


def pivot(name, parent, at):
    joint = bpy.data.objects.new(name, None)
    bpy.context.scene.collection.objects.link(joint)
    joint.parent = parent
    joint.location = at
    return joint


def build():
    shell = surface("Shell", PALETTE["shell"]["hex"], SHELL_ROUGH, SHELL_COAT)
    trim = surface("Trim", PALETTE["trim"]["hex"], TRIM_ROUGH)
    visor = surface("Visor", PALETTE["visor"]["hex"], VISOR_ROUGH, VISOR_COAT)
    lens = surface("Lens", PALETTE["lens"]["hex"], LENS_ROUGH, LENS_COAT)
    light = glow("Light")
    root = pivot("Robot", None, (0.0, 0.0, 0.0))
    torso = pivot("Torso", root, (0.0, 0.0, 0.0))
    pebble("Body", BODY_SIZE, BODY_ROUND, shell, torso, (0.0, 0.0, BODY_Z))
    for side, word in ((-1.0, "Left"), (1.0, "Right")):
        pebble(f"Foot{word}", FOOT_SIZE, FOOT_ROUND, trim, root, (side * FOOT_X, FOOT_Y, FOOT_Z))
    neck = pivot("Neck", torso, (0.0, 0.0, NECK_Z))
    rod("NeckRod", NECK_RADIUS, NECK_HEIGHT, trim, neck, (0.0, 0.0, -NECK_HEIGHT / 2.0))
    head = pivot("Head", neck, (0.0, 0.0, HEAD_Z - NECK_Z))
    pebble("Skull", HEAD_SIZE, HEAD_ROUND, shell, head, (0.0, 0.0, 0.0))
    pebble("Visor", VISOR_SIZE, VISOR_ROUND, visor, head, (0.0, VISOR_Y, VISOR_Z))
    ear_x = HEAD_SIZE[0] / 2.0 + EAR_SIZE[0] / 2.0 - EAR_SINK
    for side, word in ((-1.0, "Left"), (1.0, "Right")):
        pebble(f"Ear{word}", EAR_SIZE, EAR_ROUND, trim, head, (side * ear_x, 0.0, 0.0))
    stalk = pivot("Stalk", head, (0.0, 0.0, HEAD_SIZE[2] / 2.0 - STALK_SINK))
    rod("StalkRod", STALK_RADIUS, STALK_HEIGHT, trim, stalk, (0.0, 0.0, 0.0))
    lights = [
        ball("Tip", TIP_RADIUS, light, stalk, (0.0, 0.0, STALK_HEIGHT + TIP_RADIUS * TIP_SEAT)),
        pebble("Chest", CHEST_SIZE, CHEST_ROUND, light, torso, (0.0, CHEST_Y, CHEST_Z)),
    ]
    arms = {}
    for side, word in ((-1.0, "left"), (1.0, "right")):
        title = word.title()
        at = (side * SHOULDER[0], SHOULDER[1], SHOULDER[2])
        ball(f"Joint{title}", JOINT_RADIUS, trim, torso, at)
        shoulder = pivot(f"Shoulder{title}", torso, at)
        pebble(
            f"Arm{title}",
            ARM_SIZE,
            ARM_ROUND,
            shell,
            shoulder,
            (0.0, 0.0, ARM_RISE - ARM_SIZE[2] / 2.0),
        )
        ball(f"Hand{title}", HAND_RADIUS, trim, shoulder, (0.0, 0.0, HAND_RISE - ARM_SIZE[2]))
        arms[word] = shoulder
    return {
        "root": root,
        "torso": torso,
        "neck": neck,
        "head": head,
        "stalk": stalk,
        "arms": arms,
        "lights": lights,
        "materials": {"light": light, "lens": lens},
    }


def turned(degrees):
    return Euler([math.radians(turn) for turn in degrees])


def strike(robot, pose, eyes):
    for old in eyes:
        mesh = old.data
        bpy.data.objects.remove(old)
        bpy.data.meshes.remove(mesh)
    eyes.clear()
    robot["root"].location = (0.0, 0.0, pose["lift"])
    robot["torso"].rotation_euler = turned(pose["body"])
    robot["neck"].rotation_euler = turned(pose["head"])
    robot["stalk"].rotation_euler = turned((0.0, pose["stalk"], 0.0))
    for word, side in (("left", -1.0), ("right", 1.0)):
        swing, raise_out = pose[word]
        robot["arms"][word].rotation_euler = turned((swing, -side * raise_out, 0.0))
    shift_x, shift_z = pose["gaze"]
    for side in (-1.0, 1.0):
        for count, outline in enumerate(EYES[pose["eyes"]](side)):
            eyes.append(
                slab(
                    f"Eye{'L' if side < 0 else 'R'}{count}",
                    outline,
                    robot["materials"]["light"],
                    robot["head"],
                    (side * EYE_X + shift_x, EYE_Y - count * EYE_STACK, EYE_Z + shift_z),
                )
            )
    bpy.context.view_layer.update()


def shoot(scene, robot, lamps, eyes, name):
    lit = robot["lights"] + eyes
    solid = [
        piece for piece in scene.collection.objects if piece.type == "MESH" and piece not in lit
    ]
    passes = (
        ("", "lens", False, "Khronos PBR Neutral"),
        (".light", "light", True, "Standard"),
    )
    for suffix, material, masked, transform in passes:
        for piece in lit:
            piece.data.materials[0] = robot["materials"][material]
        for piece in solid:
            piece.is_holdout = masked
        for lamp_object in lamps:
            lamp_object.hide_render = masked
        scene.view_settings.view_transform = transform
        scene.render.filepath = str(OUT / f"{name}{suffix}.webp")
        bpy.ops.render.render(write_still=True)
    for piece in solid:
        piece.is_holdout = False
    for lamp_object in lamps:
        lamp_object.hide_render = False


def main():
    wanted = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else []
    OUT.mkdir(parents=True, exist_ok=True)
    scene = scene_setup()
    lamps = stage(scene)
    robot = build()
    eyes = []
    for name, pose in POSES.items():
        if not wanted or name in wanted:
            strike(robot, pose, eyes)
            shoot(scene, robot, lamps, eyes, name)
    strike(robot, POSES[REST], eyes)
    bpy.ops.wm.save_as_mainfile(filepath=str(HERE / "robot.blend"))
    bpy.ops.export_scene.gltf(
        filepath=str(HERE / "robot.glb"),
        export_format="GLB",
        export_apply=True,
        export_cameras=False,
        export_lights=False,
    )
    meshes = [piece for piece in scene.collection.objects if piece.type == "MESH"]
    triangles = sum(
        len(polygon.vertices) - 2 for piece in meshes for polygon in piece.data.polygons
    )
    print(f"@@JSON@@ {json.dumps({'objects': len(meshes), 'triangles': triangles})}")


main()
