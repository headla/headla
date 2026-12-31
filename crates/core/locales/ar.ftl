# كلمات الخادم نفسه بالعربية. كل مفتاح في en.ftl موجود هنا.

## عناوين أنواع المشكلات.
problem-permission-denied = الإذن مرفوض
problem-invalid-body = نص الطلب غير صالح
problem-invalid-query-parameter = معامل الاستعلام غير صالح
problem-invalid-credentials = بيانات الدخول غير صالحة
problem-invalid-token = الرمز غير صالح
problem-token-expired = انتهت صلاحية الرمز
problem-too-many-attempts = محاولات كثيرة جدًا
problem-too-many-open-requests = طلبات مفتوحة كثيرة جدًا
problem-second-factor-required = الرمز مطلوب
problem-invalid-second-factor = الرمز غير صالح
problem-second-factor-setup-required = يلزم إعداد الدخول بخطوتين
problem-setup-required = يلزم الإعداد
problem-setup-closed = الإعداد مغلق
problem-validation-failed = فشل التحقق
problem-duplicate-value = قيمة مكررة
problem-state-conflict = تعارض
problem-property-not-applicable = الخاصية لا تنطبق هنا
problem-unknown-reference = مرجع غير معروف
problem-resource-not-found = غير موجود
problem-unknown-route = العنوان غير موجود
problem-unsupported-method = الطريقة غير مسموح بها
problem-unsupported-content-type = نوع المحتوى غير مدعوم
problem-body-too-slow = نص الطلب بطيء جدًا
problem-body-too-large = نص الطلب كبير جدًا
problem-address-too-long = عنوان الطلب طويل جدًا
problem-unservable-range = لا يمكن إرسال هذا النطاق
problem-temporarily-unavailable = الخدمة غير متاحة
problem-request-took-too-long = استغرق الطلب وقتًا طويلًا
problem-internal-error = خطأ داخلي في الخادم

## الرسائل الثابتة للمشكلات.
problem-permission-denied-detail = دورك لا يسمح بهذا.
problem-invalid-credentials-detail = البريد الإلكتروني أو كلمة المرور غير صحيحة.
problem-invalid-token-detail = الرمز غير صالح.
problem-token-expired-detail = انتهت صلاحية الرمز.
problem-too-many-attempts-detail-one = محاولات كثيرة جدًا. حاول مرة أخرى بعد دقائق، عددها: { $minutes }.
problem-too-many-attempts-detail-other = محاولات كثيرة جدًا. حاول مرة أخرى بعد دقائق، عددها: { $minutes }.
problem-too-many-open-requests-detail = عدد الطلبات المفتوحة من عنوانك في وقت واحد كبير جدًا. حاول مرة أخرى عندما ينتهي بعضها.
problem-second-factor-required-detail = أدخل الرمز من تطبيق المصادقة.
problem-invalid-second-factor-detail = هذا الرمز غير صحيح.
problem-second-factor-setup-required-detail = أعدّ الدخول بخطوتين أولًا.
problem-setup-required-detail = أكمل الإعداد الأول أولًا.
problem-setup-closed-detail = تم الإعداد من قبل.
problem-request-took-too-long-detail = استغرق الطلب وقتًا طويلًا. أعد المحاولة لاحقًا، أو اطلب بيانات أقل باستخدام عامل تصفية، أو أنشئ فهرسًا للحقول التي يصفّي ويرتّب بها.
problem-temporarily-unavailable-detail = الخادم مشغول. حاول مرة أخرى بعد بضع ثوانٍ.
problem-body-too-slow-detail = وصل نص الطلب ببطء شديد. أرسل الطلب مرة أخرى.
problem-body-too-large-detail = نص الطلب كبير جدًا. أرسل بيانات أقل في الطلب الواحد.
problem-address-too-long-detail = عنوان الطلب طويل جدًا. اطلب بيانات أقل في الطلب الواحد.
problem-internal-error-detail = خطأ داخلي في الخادم.
problem-reference = { $detail } المرجع: { $reference }.

## الأدوار المدمجة.
role-anon-name = مجهول
role-anon-description = الزوار الذين لم يسجلوا الدخول
role-authenticated-name = مسجل الدخول
role-authenticated-description = كل مستخدم سجّل الدخول
role-administrator-name = المسؤول
role-administrator-description = وصول كامل إلى كل شيء

## مساعدة الحقول التي ينشئها Headla بنفسه.
field-help-primary-key = المفتاح الأساسي، يُعيَّن تلقائيًا
field-help-primary-key-given = المفتاح الأساسي، يُعطى عند إنشاء العنصر ولا يتغيّر أبدًا
field-help-link-order = ترتيب إنشاء الروابط. يملؤه Headla بنفسه.
field-help-files-storage = المكان الذي يُحفظ فيه الملف
field-help-files-title = ما تعرضه المكتبة
field-help-files-filename = الاسم الذي يُحفظ به التنزيل
field-help-files-type = نوع الملف، يُقرأ من محتواه
field-help-files-size = بايت
field-help-files-pixels = بكسل، للصورة
field-help-files-checksum = SHA-256 للبايتات
field-help-files-uploaded-by = من رفعه

## عوامل التصفية.
operator-between = بين
operator-contains = يحتوي على (مع مطابقة حالة الأحرف)
operator-contains-any-case = يحتوي على
operator-ends-with = ينتهي بـ
operator-ends-with-any-case = ينتهي بـ (أي حالة أحرف)
operator-eq = يساوي
operator-eq-any-case = يساوي (أي حالة أحرف)
operator-gt = أكبر من
operator-gte = أكبر من أو يساوي
operator-in = أحد هذه القيم
operator-is-empty = نص فارغ
operator-is-null = فارغ
operator-lt = أقل من
operator-lte = أقل من أو يساوي
operator-neq = لا يساوي
operator-neq-any-case = لا يساوي (أي حالة أحرف)
operator-not-between = ليس بين
operator-not-contains = لا يحتوي على (مع مطابقة حالة الأحرف)
operator-not-contains-any-case = لا يحتوي على
operator-not-empty = ليس نصًا فارغًا
operator-not-ends-with = لا ينتهي بـ
operator-not-in = ليس من هذه القيم
operator-not-null = غير فارغ
operator-not-starts-with = لا يبدأ بـ
operator-starts-with = يبدأ بـ
operator-starts-with-any-case = يبدأ بـ (أي حالة أحرف)
