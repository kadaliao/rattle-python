import sys
sys.argv = ["x"]
import json, random
DICT = {
    'ads_flags': 0, 'age': 18, 'bulletin_count': 0, 'comment_count': 0, 'country': 'BR', 'encrypted_id': 'G9urXXAJwjE', 'favorite_count': 9,
    'first_name': '', 'flags': 412317970704, 'friend_count': 0, 'gender': 'm', 'gender_for_display': 'Male', 'id': 302935349,
    'is_custom_profile_icon': 0, 'last_name': '', 'locale_preference': 'pt_BR', 'member': 0, 'tags': ['a', 'b', 'c', 'd', 'e', 'f', 'g'],
    'profile_foo_id': 827119638, 'secure_encrypted_id': 'Z_xxx2dYx3t4YAdnmfgyKw', 'session_number': 2, 'signup_id': '201-19225-223',
    'status': 'A', 'theme': 1, 'time_created': 1225237014, 'time_updated': 1233134493, 'unread_message_count': 0, 'user_group': '0',
    'username': 'collinwinter', 'play_count': 9, 'view_count': 7, 'zip': ''}
r = random.Random(5)
group = [{k: str(r.random() * sys.maxsize) for k in DICT} for _ in range(3)]
print(json.dumps(DICT))
print(json.dumps(group))
